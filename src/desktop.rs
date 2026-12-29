//! Windows chrome runs without initializing an OpenGL driver or a swap chain.
//! WebView2 owns and accelerates the actual web pages.
use super::*;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

struct Desktop<F> {
    init: Option<F>,
    builder: ViewportBuilder,
    state: Option<Shell>,
    ctx: Context,
    deadline: Option<Instant>,
    testing: bool,
    error: Option<winit::error::OsError>,
}
struct Shell {
    browser: Browser,
    painter: raster::Painter,
    input: egui_winit::State,
    window: Window,
    closing: bool,
    initial: bool,
}
impl Shell {
    fn draw(&mut self, ctx: &Context, testing: bool, event_loop: &ActiveEventLoop) {
        let w = &self.window;
        let info = self
            .input
            .egui_input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default();
        egui_winit::update_viewport_info(info, ctx, w, self.initial);
        self.initial = false;
        if std::mem::take(&mut self.closing) {
            info.events.push(ViewportEvent::Close);
        }
        #[allow(unused_mut)]
        let mut input = self.input.take_egui_input(w);
        #[cfg(feature = "screenshots")]
        self.browser.filter_input(ctx, &mut input);
        let before = self.browser.second_view;
        let mut output = ctx.run(input, |ctx| self.browser.tick(ctx, w));
        if before != self.browser.second_view {
            self.painter.invalidate();
        }
        self.input.handle_platform_output(w, output.platform_output);
        let cmds = output
            .viewport_output
            .remove(&ViewportId::ROOT)
            .map(|out| out.commands)
            .unwrap_or_default();
        let mut actions = vec![];
        let info = self
            .input
            .egui_input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default();
        egui_winit::process_viewport_commands(ctx, info, cmds, w, &mut actions);
        if info.close_requested() {
            if self.browser.exit.done || testing {
                event_loop.exit();
                return;
            }
            w.request_redraw();
        }
        let capture = actions
            .iter()
            .any(|a| matches!(a, egui_winit::ActionRequested::Screenshot(_)));
        let pixels = ctx.tessellate(output.shapes, output.pixels_per_point);
        let shot = self.painter.paint(
            w,
            output.textures_delta,
            pixels,
            output.pixels_per_point,
            capture,
        );
        if let Some((user_data, image)) = actions
            .into_iter()
            .find_map(|act| match act {
                egui_winit::ActionRequested::Screenshot(data) => Some(data),
                _ => None,
            })
            .zip(shot)
        {
            self.input
                .egui_input_mut()
                .events
                .push(egui::Event::Screenshot {
                    viewport_id: ViewportId::ROOT,
                    user_data,
                    image: image.into(),
                });
            w.request_redraw();
        }
    }
}
impl<F: FnOnce(&Context) -> Browser> ApplicationHandler<Instant> for Desktop<F> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let Some(init) = self.init.take() else { return };
        let w = match egui_winit::create_window(&self.ctx, el, &self.builder) {
            Ok(w) => w,
            Err(e) => {
                self.error = Some(e);
                el.exit();
                return;
            }
        };
        let input = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &w,
            Some(w.scale_factor() as f32),
            w.theme(),
            Some(8192),
        );
        let browser = init(&self.ctx);
        w.request_redraw();
        self.state = Some(Shell {
            window: w,
            input,
            browser,
            closing: false,
            initial: true,
            painter: Default::default(),
        });
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(s) = self.state.as_mut() else { return };
        if s.window.id() != id {
            return;
        }
        match event {
            WindowEvent::RedrawRequested => {
                s.draw(&self.ctx, self.testing, el);
                return;
            }
            WindowEvent::CloseRequested => s.closing = true,
            WindowEvent::Resized(_) | WindowEvent::Occluded(false) => s.painter.invalidate(),
            WindowEvent::Destroyed => {
                el.exit();
                return;
            }
            _ => {}
        }
        if s.input.on_window_event(&s.window, &event).repaint || s.closing {
            s.window.request_redraw()
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, when: Instant) {
        self.deadline = Some(self.deadline.map_or(when, |prev| prev.min(when)));
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some(time) = self.deadline {
            if time > Instant::now() {
                el.set_control_flow(ControlFlow::WaitUntil(time));
                return;
            }
            self.deadline = None;
            if let Some(s) = &self.state {
                s.window.request_redraw()
            }
        }
        el.set_control_flow(ControlFlow::Wait)
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut shell) = self.state.take() {
            shell.browser.shutdown()
        }
    }
}
pub fn run(
    builder: ViewportBuilder,
    init: impl FnOnce(&Context) -> Browser,
    testing: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let el = EventLoop::<Instant>::with_user_event().build()?;
    let proxy = el.create_proxy();
    let ctx = Context::default();
    ctx.set_request_repaint_callback(move |r| {
        if let Some(at) = Instant::now().checked_add(r.delay) {
            let _ = proxy.send_event(at);
        }
    });
    let mut desktop = Desktop {
        builder: builder.with_title("Browserust"),
        init: Some(init),
        state: None,
        ctx,
        deadline: None,
        testing,
        error: None,
    };
    el.run_app(&mut desktop)?;
    if let Some(e) = desktop.error {
        return Err(e.into());
    }
    Ok(())
}
