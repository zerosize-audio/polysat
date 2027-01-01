//! Open the plugin's real editor in a window of its own, with a sound running through it.
//!
//! `cargo run --example window -- [seconds]`, Linux with X11 only.

#[cfg(target_os = "linux")]
#[path = "support/clap.rs"]
mod clap;

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use clap::Instance;
    use clap_sys::ext::gui::{
        CLAP_EXT_GUI, CLAP_WINDOW_API_X11, clap_plugin_gui, clap_window, clap_window_handle,
    };
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt, CreateWindowAux, WindowClass};
    use x11rb::wrapper::ConnectionExt as _;

    let seconds = std::env::args().nth(1).map_or(Ok(60.0), |s| s.parse::<f32>())?;
    let p = Instance::new(c"com.zerosize-audio.polysat", 48_000.0);
    let gui: &clap_plugin_gui = p.extension(CLAP_EXT_GUI).ok_or("no editor")?;
    let api = CLAP_WINDOW_API_X11.as_ptr();

    let (x, screen) = x11rb::connect(None)?;
    let root = &x.setup().roots[screen];
    let window = x.generate_id()?;
    // SAFETY: called in the order CLAP asks for, on the thread that made the plugin.
    unsafe {
        assert!(gui.create.expect("create")(p.0, api, false));
        let (mut w, mut h) = (0, 0);
        assert!(gui.get_size.expect("get_size")(p.0, &raw mut w, &raw mut h));
        println!("the editor asks for {w}x{h}");
        x.create_window(
            root.root_depth,
            window,
            root.root,
            0,
            0,
            w as u16,
            h as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            root.root_visual,
            &CreateWindowAux::new(),
        )?
        .check()?;
        x.change_property8(
            x11rb::protocol::xproto::PropMode::REPLACE,
            window,
            x11rb::protocol::xproto::AtomEnum::WM_NAME,
            x11rb::protocol::xproto::AtomEnum::STRING,
            b"Polysat",
        )?;
        x.map_window(window)?.check()?;
        let parent = clap_window { api, specific: clap_window_handle { x11: u64::from(window) } };
        assert!(gui.set_parent.expect("set_parent")(p.0, &raw const parent));
        gui.show.expect("show")(p.0);
    }

    // The audio on this thread too, in real time.
    let start = Instant::now();
    let mut phase = 0.0_f32;
    for block in 0_u32.. {
        let at = f64::from(block) * 512.0 / 48_000.0;
        if at > f64::from(seconds) {
            break;
        }
        let hz = [220.0, 330.0, 440.0, 262.0][(at * 3.0) as usize % 4];
        let envelope = (-5.0 * (at * 3.0).fract()).exp() as f32;
        let tone: Vec<f32> = (0..512)
            .map(|_| {
                phase = (phase + hz / 48_000.0).fract();
                (phase - 0.5) * envelope
            })
            .collect();
        p.process(&mut [tone.clone(), tone]);
        p.idle();
        let size = clap::RESIZE.swap(0, Ordering::AcqRel);
        if size != 0 {
            let (w, h) = ((size >> 32) as u32, size as u32);
            println!("the editor asks for {w}x{h}");
            x.configure_window(window, &ConfigureWindowAux::new().width(w).height(h))?.check()?;
            // SAFETY: the editor was made above, on this thread.
            unsafe { gui.set_size.expect("set_size")(p.0, w, h) };
        }
        std::thread::sleep(Duration::from_secs_f64(at).saturating_sub(start.elapsed()));
    }
    // SAFETY: the editor was made above.
    unsafe { gui.destroy.expect("destroy")(p.0) };
    println!("closed");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("this example needs X11");
}
