use client::{App, Connection, Scene, ui};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{SynchronizedUpdate, execute};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn disguise_file() -> Option<PathBuf> {
    let root = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    }?;
    Some(root.join("moyu").join("disguise.txt"))
}

fn parse_disguise(value: &str) -> (Scene, bool) {
    let mut lines = value.trim().lines();
    let id = lines.next().unwrap_or_default().trim();
    let scene = Scene::ALL
        .into_iter()
        .find(|s| s.id() == id)
        .unwrap_or_default();
    (scene, lines.any(|line| line.trim() == "auto=true"))
}

fn save_disguise(path: &Path, scene: Scene, auto: bool) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let suffix = if auto { "\nauto=true" } else { "" };
    fs::write(path, format!("{}{suffix}", scene.id()))
}

#[derive(Default)]
struct MouseCapture(bool);
impl Drop for MouseCapture {
    fn drop(&mut self) {
        if self.0 {
            let _ = execute!(io::stdout(), event::DisableMouseCapture);
        }
    }
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    mut conn: Connection,
    mut app: App,
) -> io::Result<()> {
    let config = disguise_file();
    if let Some(path) = &config
        && let Ok(value) = fs::read_to_string(path)
    {
        (app.scene, app.auto_disguise) = parse_disguise(&value);
    }
    let mut dirty = true;
    let mut drawn = Instant::now();
    let mut disconnected = None;
    let mut held = None;
    let mut mouse = MouseCapture::default();
    let mut screen = terminal.get_frame().area();
    while !app.quit {
        for msg in conn.events.try_iter() {
            match msg {
                Ok(msg) => app.apply(msg),
                Err(e) => {
                    // A stale snapshot must not keep the turn indicator lit.
                    app.table = None;
                    disconnected = Some(e);
                }
            }
            dirty = true;
        }
        // A dropped connection must not uncover the terminal behind the TUI.
        if !app.disguised()
            && let Some(e) = disconnected
        {
            return Err(io::Error::other(format!("与服务端断开连接 ({e})")));
        }
        if app.wants_mouse() != mouse.0 {
            if mouse.0 {
                execute!(io::stdout(), event::DisableMouseCapture)?;
            } else {
                execute!(io::stdout(), event::EnableMouseCapture)?;
            }
            mouse.0 = !mouse.0;
        }
        let animated = app.animating();
        let interval = Duration::from_millis(if animated { 16 } else { 500 });
        if (dirty && !animated) || drawn.elapsed() >= interval {
            drawn = Instant::now();
            app.advance_pool(drawn);
            let mut draw = || {
                terminal
                    .draw(|f| {
                        screen = f.area();
                        ui::draw(f, &app);
                    })
                    .map(|_| ())
            };
            if animated {
                io::stdout().sync_update(|_| draw())??;
            } else {
                draw()?;
            }
            dirty = false;
        }
        let wait = interval
            .saturating_sub(drawn.elapsed())
            .min(Duration::from_millis(40));
        if event::poll(wait)? {
            match event::read()? {
                Event::Mouse(m) if mouse.0 => {
                    if let Some(action) = app.mouse(m, screen) {
                        conn.send(&action)?;
                    }
                    dirty = true;
                }
                Event::FocusLost => {
                    held = None;
                    app.focus_lost();
                    dirty = true;
                }
                Event::Key(k) if k.kind == KeyEventKind::Release => {
                    if held == Some(k.code) {
                        held = None;
                    }
                }
                Event::Key(k) => {
                    // Windows reports auto-repeat as another Press until key-up.
                    let ctrl_g = matches!(k.code, KeyCode::Char('g' | 'G'))
                        && k.modifiers == KeyModifiers::CONTROL;
                    if held == Some(k.code) {
                        continue;
                    }
                    let (scene, auto) = (app.scene, app.auto_disguise);
                    if let Some(action) = app.key(k) {
                        conn.send(&action)?;
                    }
                    if cfg!(windows)
                        && (matches!(k.code, KeyCode::F(2 | 6..=8))
                            || ctrl_g
                            || app.auto_disguise != auto)
                    {
                        held = Some(k.code);
                    }
                    if (app.scene, app.auto_disguise) != (scene, auto)
                        && config
                            .as_ref()
                            .is_none_or(|p| save_disguise(p, app.scene, app.auto_disguise).is_err())
                    {
                        app.apply(shared::Event::Error("无法保存伪装设置，仅本次生效".into()));
                    }
                    dirty = true;
                }
                Event::Resize(..) => {
                    app.cancel_charge();
                    dirty = true;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut args = env::args().skip(1).peekable();
    let minimal = args.next_if(|arg| arg == "--minimal").is_some();
    let address = args.next().unwrap_or_else(|| shared::ADDRESS.into());
    if matches!(address.as_str(), "--help" | "-h") {
        println!(
            "client [--minimal] [服务端地址:端口] [昵称]    默认 {}\n--minimal 极简摸鱼模式，逐行输入命令，? 查看帮助\n全屏模式下 F2 切换主题（暖炭灰、米白、纯黑白、VS Code），F6 切换极简模式\nF7 选择日志场景，菜单中按 A 开关失焦自动伪装，F8 或 Ctrl+G 手动切换日志和游戏\n日志右下角绿点表示轮到你操作",
            shared::ADDRESS
        );
        return Ok(());
    }
    let mut conn = Connection::open(&address)
        .map_err(|e| io::Error::other(format!("无法连接 {address}，请确认 server 已启动 ({e})")))?;
    let app = App::new(address);
    if minimal {
        return client::minimal::run(conn, app, args.next());
    }
    if let Some(name) = args.next() {
        conn.send(&shared::Action::Login(name))?;
    }
    let mut terminal = ratatui::try_init()?;
    let result = execute!(io::stdout(), event::EnableFocusChange)
        .and_then(|()| run(&mut terminal, conn, app));
    let cleanup = execute!(io::stdout(), event::DisableFocusChange);
    ratatui::restore();
    result.and(cleanup)
}

#[test]
fn disguise_settings_support_legacy_files_and_remember_the_toggle() {
    assert_eq!(parse_disguise("  cpp\r\n"), (Scene::Cpp, false));
    assert_eq!(
        parse_disguise("fastapi\r\nauto=true\r\n"),
        (Scene::FastApi, true)
    );
    assert_eq!(parse_disguise("bad\nauto=no"), (Scene::Vite, false));
    let path = env::temp_dir().join(format!("moyu-disguise-{}.txt", std::process::id()));
    for auto in [true, false] {
        save_disguise(&path, Scene::SpringBoot, auto).unwrap();
        let value = fs::read_to_string(&path).unwrap();
        assert_eq!(parse_disguise(&value), (Scene::SpringBoot, auto));
    }
    fs::remove_file(path).unwrap();
}
