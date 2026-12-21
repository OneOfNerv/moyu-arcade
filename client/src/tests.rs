use super::*;

#[test]
fn invalid_snapshots_are_rejected_before_drawing() {
    let mut t = playing().table.unwrap();
    assert!(validate(Event::Table(t.clone())).is_ok());
    t.hand.push(Card(99));
    assert!(validate(Event::Table(t.clone())).is_err());
    t.hand.clear();
    t.turn = 3;
    assert!(validate(Event::Table(t)).is_err());
}
use ratatui::style::Color;
use ratatui::{Terminal, backend::TestBackend};

fn luminance(color: Color) -> f64 {
    let Color::Rgb(r, g, b) = color else {
        panic!("un-themed text or background: {color:?}")
    };
    let linear = |byte: u8| {
        let n = f64::from(byte) / 255.0;
        if n <= 0.04045 {
            n / 12.92
        } else {
            ((n + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn check_theme(a: &mut App) {
    use theme::Theme::*;
    for expected in [Charcoal, Paper, Mono, VsCode] {
        assert_eq!(a.theme, expected);
        let palette = a.theme.palette();
        for (w, h) in [(48, 5), (80, 10), (64, 22), (100, 30)] {
            let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
            t.draw(|f| ui::draw(f, a)).unwrap();
            let buf = t.backend().buffer();
            assert!(
                buf.content
                    .iter()
                    .any(|c| c.bg == palette.canvas || c.bg == palette.panel)
            );
            for c in &buf.content {
                if expected == Mono {
                    for color in [c.fg, c.bg] {
                        if color == Color::Reset && c.symbol().trim().is_empty() {
                            continue;
                        }
                        assert!(
                            matches!(color, Color::Rgb(0, 0, 0) | Color::Rgb(255, 255, 255)),
                            "unexpected color {c:?}"
                        );
                    }
                }
                if c.symbol().trim().is_empty() || "─│╭╮╰╯".contains(c.symbol()) {
                    continue;
                }
                let (fg, bg) = (luminance(c.fg), luminance(c.bg));
                let contrast = (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05);
                assert!(contrast >= 4.5, "low contrast on {c:?} ({contrast})");
            }
        }
        let theme = a.theme;
        assert_eq!(press(a, Key::F(2)), None);
        assert_ne!(a.theme, theme);
    }
    assert_eq!(a.theme, Charcoal);
}

#[test]
fn compact_themes_distinguish_cursor_from_selection() {
    use ratatui::style::Modifier;
    let mut a = playing();
    press(&mut a, Key::Char(' '));
    press(&mut a, Key::Right);
    for theme in [theme::Theme::Mono, theme::Theme::VsCode] {
        a.theme = theme;
        let mut terminal = Terminal::new(TestBackend::new(48, 5)).unwrap();
        for cursor_selected in [false, true] {
            terminal.draw(|f| ui::draw(f, &a)).unwrap();
            let cells = terminal.backend().buffer();
            let threes = (0..48)
                .map(|x| &cells[(x, 2)])
                .filter(|cell| cell.symbol() == "3")
                .collect::<Vec<_>>();
            let [selected, cursor, normal] = threes.as_slice() else {
                panic!("missing cards")
            };
            assert_ne!(selected.bg, normal.bg);
            assert_eq!(cursor.bg == selected.bg, cursor_selected);
            assert!(cursor.modifier.contains(Modifier::UNDERLINED));
            assert!(!selected.modifier.contains(Modifier::UNDERLINED));
            press(&mut a, Key::Char(' '));
        }
    }
}

#[test]
fn palettes_cover_login_lobby_table_and_overlays() {
    let mut a = App::new(ADDRESS.into());
    press(&mut a, Key::Char('夏'));
    check_theme(&mut a);
    assert_eq!(a.input, "夏");
    a.apply(Event::Lobby {
        name: "夏".into(),
        rooms: vec![Listing {
            game: Game::Landlord,
            id: 1001,
            host: "甲".into(),
            seats: 2,
            phase: Phase::Waiting,
        }],
        online: 3,
    });
    check_theme(&mut a);
    assert!(render(&a, 64, 22).contains("退出"));
    press(&mut a, Key::Char('1'));
    check_theme(&mut a);
    press(&mut a, Key::F(7));
    check_theme(&mut a);
    press(&mut a, Key::Esc);
    press(&mut a, Key::F(6));
    check_theme(&mut a);
    let mut a = playing();
    press(&mut a, Key::Right);
    press(&mut a, Key::Char(' '));
    check_theme(&mut a);
    assert!(render(&a, 64, 22).contains('✓'));
    a.apply(Event::Error("牌型无效".into()));
    check_theme(&mut a);
    assert_eq!(a.error, "牌型无效");
    press(&mut a, Key::Char('/'));
    press(&mut a, Key::Char('好'));
    check_theme(&mut a);
    assert_eq!(a.input, "好");
    assert!(a.selected.contains(&Card(1)));
    for mode in [Mode::Help, Mode::Confirm] {
        a.mode = mode;
        check_theme(&mut a);
    }
    a.mode = Mode::Normal;
    a.table.as_mut().unwrap().turn = 1;
    for phase in [
        Phase::Playing,
        Phase::Bidding,
        Phase::Waiting,
        Phase::Finished,
    ] {
        a.table.as_mut().unwrap().phase = phase;
        check_theme(&mut a);
    }
}

fn press(a: &mut App, k: Key) -> Option<Action> {
    a.key(KeyEvent::new(k, KeyModifiers::NONE))
}

fn command(a: &mut App, line: &str) -> Option<Action> {
    for c in line.chars() {
        assert_eq!(press(a, Key::Char(c)), None);
    }
    press(a, Key::Enter)
}

#[test]
fn minimal_login_and_room_commands() {
    let mut a = App::new(ADDRESS.into());
    press(&mut a, Key::Char('鱼'));
    press(&mut a, Key::F(6));
    assert!(render(&a, 31, 4).contains("> 鱼_"));
    assert_eq!(command(&mut a, "A"), Some(Action::Login("鱼A".into())));
    a.apply(Event::Lobby {
        name: "鱼A".into(),
        online: 2,
        rooms: vec![Listing {
            id: 1001,
            host: "甲".into(),
            game: Game::Gomoku,
            seats: 1,
            phase: Phase::Waiting,
        }],
    });
    for (key, create) in [
        ("1", Action::Create),
        ("2", Action::CreateGomoku),
        ("3", Action::CreateMahjong(MahjongRule::PushDown)),
        ("4", Action::CreateMahjong(MahjongRule::BloodFlow)),
    ] {
        command(&mut a, key);
        assert_eq!(command(&mut a, "N"), Some(create));
        assert_eq!(
            command(&mut a, "1001"),
            (key == "2").then_some(Action::Join(1001))
        );
        command(&mut a, "back");
    }
    command(&mut a, "q");
    assert!(a.quit);
}

#[test]
fn minimal_preserves_drafts_selections_and_disguise() {
    let mut a = playing();
    press(&mut a, Key::Char(' '));
    press(&mut a, Key::Char('/'));
    press(&mut a, Key::Char('草'));
    press(&mut a, Key::F(6));
    assert!(render(&a, 48, 5).contains("/草"));
    press(&mut a, Key::F(8));
    assert!(!render(&a, 48, 5).contains("/草"));
    assert_eq!(command(&mut a, "leave"), None);
    press(&mut a, Key::F(8));
    press(&mut a, Key::F(6));
    assert!(a.mode == Mode::Chat);
    assert!(a.selected.contains(&Card(0)));
    press(&mut a, Key::F(6));
    assert_eq!(
        command(&mut a, "稿 Ab"),
        Some(Action::Chat("草稿 Ab".into()))
    );
    command(&mut a, "leave");
    assert!(render(&a, 48, 5).contains("确认"));
    assert_eq!(command(&mut a, "n"), None);
    command(&mut a, "leave");
    assert_eq!(command(&mut a, "y"), Some(Action::Leave));
}

#[test]
fn minimal_landlord_uses_distinct_cards_and_explicit_hint_confirmation() {
    let mut a = playing();
    press(&mut a, Key::F(6));
    assert_eq!(command(&mut a, "h"), None);
    assert!(render(&a, 48, 5).contains("go 打出"));
    let selected = a.selected.iter().copied().collect();
    assert_eq!(command(&mut a, "go"), Some(Action::Play(selected)));
    assert_eq!(command(&mut a, "p"), Some(Action::Pass));
    for (cmd, ids) in [
        ("66", vec![12, 13]),
        ("10JQKA", vec![28, 33, 37, 43, 47]),
        ("X d", vec![52, 53]),
        ("Q", vec![37]),
    ] {
        assert_eq!(
            command(&mut a, cmd),
            Some(Action::Play(ids.into_iter().map(Card).collect()))
        );
    }
    assert_eq!(command(&mut a, "666"), None);
    assert!(!a.error.is_empty());
    a.table.as_mut().unwrap().phase = Phase::Bidding;
    assert_eq!(command(&mut a, "3"), Some(Action::Bid(3)));
    a.table.as_mut().unwrap().turn = 1;
    assert_eq!(command(&mut a, "0"), None);
    a.table.as_mut().unwrap().phase = Phase::Finished;
    assert_eq!(command(&mut a, "r"), Some(Action::Ready));
    assert_eq!(command(&mut a, "b"), Some(Action::Fill));
}

fn render(a: &App, w: u16, h: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| ui::draw(f, a)).unwrap();
    let buf = terminal.backend().buffer();
    let mut lines = vec![];
    for y in 0..h {
        let mut text = String::new();
        let mut x = 0;
        while x < w {
            let symbol = buf[(x, y)].symbol();
            text.push_str(symbol);
            x += unicode_width::UnicodeWidthStr::width(symbol).max(1) as u16;
        }
        lines.push(text.trim_end().to_owned());
    }
    lines.join("\n")
}

fn playing() -> App {
    let mut a = App::new(ADDRESS.into());
    a.name = "小夏".into();
    let seats = ["小夏", "东东", "阿九"]
        .into_iter()
        .map(|name| Seat {
            name: name.into(),
            bot: false,
            left: 17,
            score: 0,
            delta: 0,
            status: String::new(),
            ready: true,
        })
        .collect();
    a.apply(Event::Table(Box::new(Table {
        board: None,
        mahjong: None,
        id: 1001,
        me: 0,
        seats,
        phase: Phase::Playing,
        turn: 0,
        seconds: 45,
        landlord: Some(0),
        bid: 3,
        multiplier: 1,
        hand: vec![
            0, 1, 2, 4, 5, 8, 12, 13, 17, 19, 23, 24, 28, 29, 33, 37, 43, 47, 52, 53,
        ]
        .into_iter()
        .map(Card)
        .collect(),
        kitty: vec![Card(0), Card(17), Card(37)],
        last: Some((2, vec![Card(9), Card(10)])),
        result: String::new(),
        log: vec!["阿九  对子  5 5".into()],
    })));
    a
}

#[test]
fn disguise_covers_every_scene_and_keeps_the_latest_game_state() {
    let mut a = playing();
    press(&mut a, Key::Char(' '));
    press(&mut a, Key::Char('/'));
    press(&mut a, Key::Char('草'));
    let theme = a.theme;
    for (i, marker) in [
        "vite build",
        "Uvicorn running",
        "DispatcherServlet",
        "Building CXX",
    ]
    .into_iter()
    .enumerate()
    {
        press(&mut a, Key::F(7));
        for (w, h) in [(48, 5), (90, 25)] {
            let picker = render(&a, w, h);
            for label in ["Vite", "FastAPI", "Spring Boot", "CMake", "Esc"] {
                assert!(picker.contains(label), "{picker}");
            }
        }
        press(&mut a, Key::Char((b'1' + i as u8) as char));
        assert_eq!(a.scene, Scene::ALL[i]);
        assert_eq!(press(&mut a, Key::F(8)), None);
        let first = render(&a, 140, 25);
        assert!(first.contains(marker), "{first}");
        for key in [
            Key::F(7),
            Key::F(2),
            Key::Esc,
            Key::Char('q'),
            Key::Enter,
            Key::Char('1'),
        ] {
            assert_eq!(press(&mut a, key), None);
        }
        a.key(KeyEvent::new(Key::Char('c'), KeyModifiers::CONTROL));
        a.key(KeyEvent::new_with_kind(
            Key::F(8),
            KeyModifiers::NONE,
            KeyEventKind::Repeat,
        ));
        assert!(a.disguised() && !a.quit && !a.choosing_scene);
        assert_eq!(a.theme, theme);
        let mut table = a.table.clone().unwrap();
        table.seconds = 33;
        a.apply(Event::Table(table));
        a.apply(Event::Error("错误提示".into()));
        a.disguised_since = Some(SystemTime::now() - Duration::from_secs(1000));
        assert_ne!(render(&a, 140, 25), first);
        for (w, h) in [(25, 3), (48, 5), (80, 22), (140, 50)] {
            let screen = render(&a, w, h);
            assert!(!screen.trim().is_empty());
            for hidden in [
                "放大",
                "错误提示",
                "草",
                "小夏",
                "聊天",
                "F8",
                "摸鱼",
                "牌",
                "伪装",
            ] {
                assert!(!screen.contains(hidden), "{screen}");
            }
        }
        a.key(KeyEvent::new(Key::Char('g'), KeyModifiers::CONTROL));
        assert!(!a.disguised());
        assert!(render(&a, 80, 22).contains("草"));
        assert_eq!(a.table.as_ref().unwrap().seconds, 33);
        assert_eq!(a.error, "错误提示");
        assert!(a.selected.contains(&Card(0)));
    }
    assert_eq!(press(&mut a, Key::Enter), Some(Action::Chat("草".into())));
}

#[test]
fn disguise_restores_login_dialogs_and_picker_even_across_lobby_updates() {
    let mut a = App::new(ADDRESS.into());
    press(&mut a, Key::Char('夏'));
    for picker in [false, true] {
        a.choosing_scene = picker;
        let before = render(&a, 48, 5);
        press(&mut a, Key::F(8));
        assert!(render(&a, 48, 5).contains("vite"));
        press(&mut a, Key::F(8));
        assert_eq!(render(&a, 48, 5), before);
    }
    press(&mut a, Key::Esc);
    assert!(!a.quit && !a.choosing_scene);
    assert_eq!(a.input, "夏");
    let mut a = playing();
    for mode in [Mode::Help, Mode::Confirm] {
        a.mode = mode;
        let before = render(&a, 48, 5);
        press(&mut a, Key::F(8));
        assert_eq!(press(&mut a, Key::Enter), None);
        press(&mut a, Key::F(8));
        assert_eq!(render(&a, 48, 5), before);
    }
    press(&mut a, Key::F(8));
    a.apply(Event::Lobby {
        name: "夏".into(),
        rooms: vec![],
        online: 1,
    });
    assert!(render(&a, 80, 22).contains("vite"));
    press(&mut a, Key::F(8));
    assert!(render(&a, 80, 22).contains("选择游戏"));
}

#[test]
fn lobby_keys_and_nickname() {
    let mut a = App::new(ADDRESS.into());
    assert!(render(&a, 80, 24).contains("昵称"));
    press(&mut a, Key::Char('鱼'));
    assert_eq!(press(&mut a, Key::Enter), Some(Action::Login("鱼".into())));
    a.apply(Event::Lobby {
        name: "鱼".into(),
        rooms: (1..=30)
            .map(|id| Listing {
                game: Game::Landlord,
                id,
                host: "小明".into(),
                seats: 1,
                phase: Phase::Waiting,
            })
            .collect(),
        online: 31,
    });
    assert!(render(&a, 64, 22).contains("选择游戏"));
    press(&mut a, Key::Enter);
    for _ in 0..35 {
        press(&mut a, Key::Down);
    }
    assert!(render(&a, 64, 22).contains("#30"));
    assert_eq!(press(&mut a, Key::Enter), Some(Action::Join(30)));
    assert_eq!(press(&mut a, Key::Char('n')), Some(Action::Create));
    press(&mut a, Key::Esc);
    press(&mut a, Key::Char('2'));
    assert_eq!(press(&mut a, Key::Char('N')), Some(Action::CreateGomoku));
}

#[test]
fn gomoku_keys_and_scrolling_board() {
    let mut app = playing();
    let mut t = app.table.take().unwrap();
    t.seats.truncate(2);
    t.hand.clear();
    t.last = None;
    t.landlord = None;
    t.kitty.clear();
    t.log = vec![
        "小夏 执黑先行".into(),
        "● 黑  H8  小夏".into(),
        "○ 白  I8  东东".into(),
    ];
    let mut b = Board::default();
    b.cells[7][7] = Some(Stone::Black);
    b.cells[7][8] = Some(Stone::White);
    b.last = Some((8, 7));
    t.board = Some(b);
    app.apply(validate(Event::Table(t.clone())).unwrap());
    press(&mut app, Key::F(6));
    for invalid in ["黑", "P1", "a0", "a16", "h8", "h", "2"] {
        assert_eq!(command(&mut app, invalid), None);
        assert!(!app.error.is_empty());
    }
    command(&mut app, "s");
    let text = render(&app, 36, 26);
    assert!(text.contains("ABCDEFGH") && text.contains(".......XO......"));
    assert_eq!(command(&mut app, "O15"), Some(Action::Place((14, 14))));
    press(&mut app, Key::F(6));
    press(&mut app, Key::Home);
    check_theme(&mut app);
    for (w, h) in [(48, 5), (48, 18), (80, 24)] {
        let screen = render(&app, w, h);
        println!("{screen}");
        for key in [
            "五子棋",
            "你的回合",
            "[●]",
            "○",
            "上一手 I8",
            "落子",
            "离开",
        ] {
            assert!(screen.contains(key), "{w}×{h} missing {key}");
        }
        if h >= 18 {
            assert!(screen.contains("┌") && screen.contains("┘"));
        }
    }
    press(&mut app, Key::Char('l'));
    assert_eq!(app.point, (8, 7));
    assert_eq!(press(&mut app, Key::Enter), None);
    assert!(app.error.contains("已有棋子"));
    for _ in 0..SIZE {
        press(&mut app, Key::Char('s'));
        press(&mut app, Key::Right);
    }
    assert!(render(&app, 48, 5).contains("O15"));
    assert_eq!(
        press(&mut app, Key::Char(' ')),
        Some(Action::Place((14, 14)))
    );
    press(&mut app, Key::Char('?'));
    assert!(render(&app, 48, 5).contains("五子棋快捷键"));
    t.board.as_mut().unwrap().last = Some((SIZE, 0));
    assert!(validate(Event::Table(t)).is_err());
}
#[test]
fn selecting_hints_chat_and_leave() {
    let mut a = playing();
    press(&mut a, Key::Right);
    press(&mut a, Key::Char(' '));
    assert_eq!(press(&mut a, Key::Enter), Some(Action::Play(vec![Card(1)])));
    press(&mut a, Key::Char('h'));
    let first = a.selected.clone();
    assert_eq!(first.len(), 2);
    press(&mut a, Key::Tab);
    assert_ne!(first, a.selected);
    let second = a.selected.clone();
    press(&mut a, Key::Char('/'));
    press(&mut a, Key::Char('p'));
    assert_eq!(press(&mut a, Key::Enter), Some(Action::Chat("p".into())));
    assert_eq!(a.selected, second);
    press(&mut a, Key::Esc);
    assert!(a.selected.is_empty());
    press(&mut a, Key::Esc);
    assert!(render(&a, 80, 24).contains("中止"));
    assert_eq!(press(&mut a, Key::Enter), Some(Action::Leave));
}
#[test]
fn twenty_cards_fit_in_small_and_large_terminals() {
    let mut a = playing();
    press(&mut a, Key::Char('h'));
    for (w, h) in [(48, 5), (60, 20), (64, 22), (80, 24), (100, 28), (140, 50)] {
        let screen = render(&a, w, h);
        if w == 80 || w == 100 {
            println!("{screen}");
        }
        for marker in [
            "手牌 20 张",
            "大",
            "小",
            "已选 2 张",
            "对子",
            "地主",
            "你的回合",
            "?",
            "帮助",
        ] {
            assert!(screen.contains(marker), "{marker} missing at {w}×{h}");
        }
    }
    assert!(render(&a, 47, 20).contains("放大"));
    assert!(render(&a, 80, 4).contains("放大"));
    press(&mut a, Key::Char('?'));
    assert!(render(&a, 64, 22).contains("快捷键"));
}

#[test]
fn short_terminals_cover_every_stage_and_popup() {
    let mut login = App::new(ADDRESS.into());
    press(&mut login, Key::Char('夏'));
    let mut lobby = App::new(ADDRESS.into());
    lobby.apply(Event::Lobby {
        name: "夏".into(),
        online: 23,
        rooms: (1..=23)
            .map(|id| Listing {
                game: Game::Landlord,
                id,
                host: "一二三四五六七八九十".into(),
                seats: 1,
                phase: Phase::Waiting,
            })
            .collect(),
    });
    press(&mut lobby, Key::Enter);
    for _ in 0..22 {
        press(&mut lobby, Key::Down);
    }
    let mut game = playing();
    for (w, h) in [
        (48, 5),
        (60, 7),
        (80, 8),
        (140, 10),
        (96, 12),
        (120, 15),
        (63, 21),
    ] {
        let verify = |a: &App, markers: &[&str]| {
            let screen = render(a, w, h);
            for marker in markers {
                assert!(
                    screen.contains(marker),
                    "missing {marker} at {w} × {h}\n{screen}"
                );
            }
        };
        verify(&login, &["输入昵称", "夏", "进入大厅", "退出"]);
        verify(&lobby, &["#23 ", "加入", "建房", "退出"]);
        for (phase, markers) in [
            (Phase::Waiting, &["等待开局", "准备", "离开"][..]),
            (Phase::Bidding, &["叫地主", "不叫", "可叫", "你的回合"]),
            (Phase::Finished, &["农民获胜", "本局", "准备"]),
            (
                Phase::Playing,
                &["阿九", "对子", "手牌 20 张", "Enter", "出牌", "帮助"],
            ),
        ] {
            let t = game.table.as_mut().unwrap();
            t.phase = phase;
            t.bid = 1;
            t.result = "农民获胜".into();
            verify(&game, markers);
        }
        for (mode, markers) in [
            (Mode::Help, &["快捷键", "切换", "返回"][..]),
            (Mode::Confirm, &["中止", "确认离开", "取消"]),
            (Mode::Chat, &["聊天", "发送", "取消"]),
        ] {
            game.mode = mode;
            verify(&game, markers);
        }
        game.mode = Mode::Normal;
    }
}

#[test]
fn resize_keeps_cursor_selection_and_all_cards() {
    let mut a = playing();
    press(&mut a, Key::End);
    press(&mut a, Key::Char(' '));
    a.table.as_mut().unwrap().last = None;
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    for h in (5..=24).rev().chain(5..=24) {
        for w in [48, 59, 60, 63, 64, 80, 120, 180] {
            terminal.backend_mut().resize(w, h);
            terminal.draw(|f| ui::draw(f, &a)).unwrap();
            let palette = a.theme.palette();
            let cells = &terminal.backend().buffer().content;
            // A raised card can be on a different row. Read rank glyphs
            // in column order, including the two cells of each 10.
            let mut ranks: Vec<_> = cells
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    (c.bg == palette.card.bg || c.bg == palette.selected.bg)
                        && c.modifier.contains(ratatui::style::Modifier::BOLD)
                        && !c.symbol().trim().is_empty()
                })
                .map(|(i, c)| (i % w as usize, c.symbol()))
                .collect();
            ranks.sort_by_key(|&(x, _)| x);
            let ranks = ranks.into_iter().map(|(_, s)| s).collect::<String>();
            let expected = a
                .table
                .as_ref()
                .unwrap()
                .hand
                .iter()
                .map(|c| c.label())
                .collect::<String>();
            assert_eq!(ranks, expected, "{w} × {h} lost hand");
            assert!(
                cells
                    .iter()
                    .any(|c| c.bg == palette.selected.bg && c.symbol() == "大")
            );
            if h >= 7 {
                assert!(cells.iter().any(|c| c.symbol() == "▲"));
            }
        }
    }
    assert_eq!(
        press(&mut a, Key::Enter),
        Some(Action::Play(vec![Card(53)]))
    );
}

#[test]
fn preview_short_tables() {
    let mut a = playing();
    press(&mut a, Key::Char('h'));
    for (w, h) in [(48, 5), (80, 8), (120, 10), (98, 12), (100, 16)] {
        let screen = render(&a, w, h);
        println!("{w}×{h}\n{screen}");
        assert!(screen.contains("已选 2 张"));
    }
}

#[test]
fn game_selection_filters_rooms_and_returns_to_menu() {
    let mut a = App::new(ADDRESS.into());
    a.apply(Event::Lobby {
        name: "我".into(),
        online: 5,
        rooms: GAMES
            .iter()
            .enumerate()
            .map(|(i, &game)| Listing {
                id: 1001 + i as Id,
                game,
                host: "小明".into(),
                seats: 1,
                phase: Phase::Waiting,
            })
            .collect(),
    });
    for (i, game) in GAMES.iter().enumerate() {
        for (w, h) in [(48, 5), (60, 14), (80, 20)] {
            let menu = render(&a, w, h);
            for g in GAMES {
                assert!(menu.contains(g.label()), "{menu}");
            }
        }
        assert_eq!(press(&mut a, Key::Enter), None);
        assert_eq!(a.rooms.len(), 1);
        assert_eq!(a.rooms[0].game, *game);
        assert_eq!(
            press(&mut a, Key::Enter),
            Some(Action::Join(1001 + i as Id))
        );
        if let Game::Mahjong(rule) = game {
            assert_eq!(
                press(&mut a, Key::Char('n')),
                Some(Action::CreateMahjong(*rule))
            );
        }
        press(&mut a, Key::Esc);
        assert!(!a.quit);
        press(&mut a, Key::Down);
    }
}

#[test]
fn mahjong_layout_and_actions() {
    use MahjongMove::*;
    let mut a = playing();
    let mut t = a.table.take().unwrap();
    t.hand.clear();
    t.landlord = None;
    t.last = None;
    t.kitty.clear();
    t.seats.push(Seat {
        name: "小满".into(),
        ..t.seats[0].clone()
    });
    t.log = vec!["东家 打出 1万".into()];
    let mut m = MahjongView {
        rule: MahjongRule::BloodFlow,
        step: MahjongStep::Exchange,
        dealer: 0,
        wall: 56,
        hand: [0, 0, 0, 1, 2, 3, 9, 10, 11, 12, 13, 14, 19]
            .map(Tile)
            .to_vec(),
        drawn: None,
        seats: Default::default(),
        offer: None,
        can_exchange: true,
        choices: vec![],
    };
    let show = |a: &mut App, m: &MahjongView| {
        let mut table = t.clone();
        table.mahjong = Some(m.clone());
        a.apply(validate(Event::Table(table)).unwrap());
    };
    show(&mut a, &m);
    press(&mut a, Key::F(6));
    assert_eq!(command(&mut a, "1 2 2"), None);
    assert_eq!(command(&mut a, "1 2 7"), None);
    assert_eq!(
        command(&mut a, "1 2 3"),
        Some(Action::Mahjong(Exchange([Tile(0); 3])))
    );
    press(&mut a, Key::F(6));
    for _ in 0..3 {
        press(&mut a, Key::Char(' '));
        press(&mut a, Key::Right);
    }
    check_theme(&mut a);
    assert_eq!(
        press(&mut a, Key::Enter),
        Some(Action::Mahjong(Exchange([Tile(0); 3])))
    );
    m.can_exchange = false;
    m.step = MahjongStep::Missing;
    m.choices = vec![Missing(0), Missing(1), Missing(2)];
    show(&mut a, &m);
    press(&mut a, Key::F(6));
    assert_eq!(command(&mut a, "3"), Some(Action::Mahjong(Missing(2))));
    press(&mut a, Key::F(6));
    assert_eq!(
        press(&mut a, Key::Char('3')),
        Some(Action::Mahjong(Missing(2)))
    );
    m.seats[0].missing = Some(2);
    m.step = MahjongStep::Discard;
    m.hand.push(Tile(20));
    m.drawn = Some(Tile(20));
    m.choices = vec![Discard(Tile(19)), Discard(Tile(20))];
    show(&mut a, &m);
    press(&mut a, Key::F(6));
    assert!(render(&a, 48, 5).contains("14:3条"));
    assert_eq!(command(&mut a, "1"), None);
    assert_eq!(
        command(&mut a, "14"),
        Some(Action::Mahjong(Discard(Tile(20))))
    );
    press(&mut a, Key::F(6));
    check_theme(&mut a);
    for (w, h) in [(48, 5), (58, 11), (80, 22), (120, 36)] {
        let screen = render(&a, w, h);
        if w <= 80 {
            println!("{screen}");
        }
        for marker in ["四川血流到底", "缺条", "你的回合", "出牌", "3条"] {
            assert!(
                screen.contains(marker),
                "{marker} missing at {w} × {h}\n{screen}"
            );
        }
    }
    assert_eq!(
        press(&mut a, Key::Enter),
        Some(Action::Mahjong(Discard(Tile(20))))
    );
    m.step = MahjongStep::Claim;
    m.drawn = None;
    m.hand.pop();
    m.offer = Some((1, Tile(0)));
    m.choices = vec![Pong, Kong(Tile(0)), Skip];
    show(&mut a, &m);
    for (key, mv) in [('p', Pong), ('g', Kong(Tile(0))), ('0', Skip)] {
        assert_eq!(press(&mut a, Key::Char(key)), Some(Action::Mahjong(mv)));
        press(&mut a, Key::F(6));
        assert_eq!(command(&mut a, &key.to_string()), Some(Action::Mahjong(mv)));
        press(&mut a, Key::F(6));
    }
    m.choices = vec![Kong(Tile(0)), Kong(Tile(1))];
    show(&mut a, &m);
    press(&mut a, Key::F(6));
    assert_eq!(command(&mut a, "g"), None);
    assert_eq!(command(&mut a, "g 4"), Some(Action::Mahjong(Kong(Tile(1)))));
    m.choices = vec![Win, Skip];
    show(&mut a, &m);
    assert_eq!(command(&mut a, "h"), Some(Action::Mahjong(Win)));
    press(&mut a, Key::F(6));
    assert_eq!(press(&mut a, Key::Char('h')), Some(Action::Mahjong(Win)));
    press(&mut a, Key::Char('?'));
    assert!(render(&a, 48, 5).contains("麻将快捷键"));
    m.hand.push(Tile(27));
    t.mahjong = Some(m);
    assert!(validate(Event::Table(t)).is_err());
}
