use client::{App, Connection, Scene, ui};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn scene_file() -> Option<PathBuf> {
    let root = if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    }?;
    Some(root.join("moyu").join("disguise.txt"))
}

fn load_scene(path: &Path) -> Option<Scene> {
    let value = fs::read_to_string(path).ok()?;
    Scene::ALL.into_iter().find(|s| s.id() == value.trim())
}

fn save_scene(path: &Path, scene: Scene) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, scene.id())
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    mut conn: Connection,
    mut app: App,
) -> io::Result<()> {
    let config = scene_file();
    app.scene = config.as_deref().and_then(load_scene).unwrap_or_default();
    let mut dirty = true;
    let mut drawn = Instant::now();
    let mut disconnected = None;
    let mut held = None;
    while !app.quit {
        for msg in conn.events.try_iter() {
            match msg {
                Ok(msg) => app.apply(msg),
                Err(e) => disconnected = Some(e),
            }
            dirty = true;
        }
        // A dropped connection must not uncover the terminal behind the TUI.
        if !app.disguised()
            && let Some(e) = disconnected
        {
            return Err(io::Error::other(format!("与服务端断开连接 ({e})")));
        }
        if dirty || drawn.elapsed() >= Duration::from_millis(500) {
            terminal.draw(|f| ui::draw(f, &app))?;
            dirty = false;
            drawn = Instant::now();
        }
        if event::poll(Duration::from_millis(40))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Release => {
                    if held == Some(k.code) {
                        held = None;
                    }
                }
                Event::Key(k) => {
                    // Windows reports auto-repeat as another Press until key-up.
                    let ctrl_g = matches!(k.code, KeyCode::Char('g' | 'G'))
                        && k.modifiers == KeyModifiers::CONTROL;
                    if cfg!(windows) && (matches!(k.code, KeyCode::F(2 | 6..=8)) || ctrl_g) {
                        if held == Some(k.code) {
                            continue;
                        }
                        held = Some(k.code);
                    }
                    let scene = app.scene;
                    if let Some(action) = app.key(k) {
                        conn.send(&action)?;
                    }
                    if app.scene != scene
                        && config
                            .as_ref()
                            .is_none_or(|p| save_scene(p, app.scene).is_err())
                    {
                        app.apply(shared::Event::Error("无法保存伪装场景，仅本次生效".into()));
                    }
                    dirty = true;
                }
                Event::Resize(..) => dirty = true,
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
            "client [--minimal] [服务端地址:端口] [昵称]    默认 {}\n--minimal 极简摸鱼模式，逐行输入命令，? 查看帮助\n全屏模式下 F2 切换主题（暖炭灰、米白、纯黑白、VS Code），F6 切换极简模式，F7 选择伪装场景，F8 或 Ctrl+G 切换日志和游戏",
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
    let result = run(&mut terminal, conn, app);
    ratatui::restore();
    result
}
