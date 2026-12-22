use ratatui::{
    prelude::*,
    widgets::{Paragraph, Wrap},
};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    #[default]
    Vite,
    FastApi,
    SpringBoot,
    Cpp,
}

impl Scene {
    pub const ALL: [Self; 4] = [Self::Vite, Self::FastApi, Self::SpringBoot, Self::Cpp];

    pub fn id(self) -> &'static str {
        match self {
            Self::Vite => "vite",
            Self::FastApi => "fastapi",
            Self::SpringBoot => "springboot",
            Self::Cpp => "cpp",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Vite => "npm / Vite         打包构建",
            Self::FastApi => "Python / FastAPI   接口调试",
            Self::SpringBoot => "Java / Spring Boot 服务调试",
            Self::Cpp => "C++ / CMake        编译链接",
        }
    }

    // Derive only the visible tail from elapsed time. Redraws, resizing and
    // incoming game events must not advance the log or grow a history buffer.
    pub(crate) fn draw(self, f: &mut Frame, since: SystemTime, needs_action: bool) {
        let area = f.area();
        if area.is_empty() {
            return;
        }
        let ms = since.elapsed().unwrap_or_default().as_millis() as u64;
        let last = match self {
            Self::Vite => {
                // Watch mode pauses between builds.
                let tick = ms / 500 + 4;
                tick / 24 * 13 + (tick % 24).min(12)
            }
            Self::FastApi => 8 + ms / 1500,
            Self::SpringBoot => 9 + ms / 500,
            Self::Cpp => 12 + ms / 1000,
        };
        let epoch_ms = since
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let start = last.saturating_sub(u64::from(area.height) - 1);
        let lines = (start..=last)
            .map(|i| match self {
                Self::Vite => vite(i),
                Self::FastApi => fastapi(i),
                Self::SpringBoot => spring(i, epoch_ms.saturating_sub(9 * 500) + i * 500),
                Self::Cpp => cpp(i),
            })
            .collect::<Vec<_>>();
        // Keep wrapping stable when the indicator appears or disappears.
        let log_area = Rect {
            width: area.width.saturating_sub(2).max(1),
            ..area
        };
        let logs = Paragraph::new(lines).wrap(Wrap { trim: false });
        let scroll = logs
            .line_count(log_area.width)
            .saturating_sub(area.height as usize);
        f.render_widget(logs.scroll((scroll as u16, 0)), log_area);
        if needs_action {
            let corner = Rect::new(area.right() - 1, area.bottom() - 1, 1, 1);
            f.render_widget("●".green(), corner);
        }
    }
}

fn vite(i: u64) -> Line<'static> {
    let build = i / 13;
    let hash = (build as u32).wrapping_mul(0x45d9f3b) ^ 0x7a26bd19;
    match i % 13 {
        0 if build == 0 => "> dashboard@1.0.0 build".into(),
        1 if build == 0 => "> vite build --watch".into(),
        0 => "file changed: src/views/Overview.vue".dim().into(),
        1 => "build started...".cyan().into(),
        2 => "vite v6.3.5 building for production...".green().into(),
        3 => "transforming (164) src/router/index.ts".into(),
        4 => "transforming (829) node_modules/lodash-es/map.js".into(),
        5 => "✓ 1482 modules transformed.".green().into(),
        6 => "rendering chunks...".into(),
        7 => "computing gzip size...".into(),
        8 => "dist/index.html                   0.53 kB │ gzip:   0.32 kB".into(),
        9 => "dist/assets/index-BwU4gkV2.css   38.17 kB │ gzip:   7.04 kB"
            .magenta()
            .into(),
        10 => "dist/assets/vendor-DzLps4qA.js  326.81 kB │ gzip: 105.77 kB"
            .cyan()
            .into(),
        11 => format!("dist/assets/index-{hash:08x}.js   86.24 kB │ gzip:  26.10 kB")
            .cyan()
            .into(),
        _ => format!("✓ built in {} ms.", 4932 + hash % 950)
            .green()
            .into(),
    }
}

const ROUTES: [&str; 6] = [
    "/api/v1/projects",
    "/api/v1/projects/42",
    "/api/v1/projects/42/tasks",
    "/api/v1/users/me",
    "/api/v1/notifications?limit=20",
    "/health",
];

fn fastapi(i: u64) -> Line<'static> {
    let msg = match i {
        0 => return "uvicorn app.main:app --reload --log-level debug".into(),
        1 => "Will watch for changes in these directories: ['src']".into(),
        2 => "Uvicorn running on http://127.0.0.1:8000 (Press CTRL+C to quit)".into(),
        3 => "Started reloader process [18312] using WatchFiles".into(),
        4 => "Started server process [18904]".into(),
        5 => "Waiting for application startup.".into(),
        6 => "Application startup complete.".into(),
        _ => {
            let path = ROUTES[(i as usize - 7) % ROUTES.len()];
            let port = 51204 + i / 3 % 9000;
            return Line::from(vec![
                "INFO:     ".green(),
                format!("127.0.0.1:{port} - \"GET {path} HTTP/1.1\" ").into(),
                "200 OK".green(),
            ]);
        }
    };
    Line::from(vec!["INFO:     ".green(), msg])
}

fn spring(i: u64, ms: u64) -> Line<'static> {
    let clock = format!(
        "{:02}:{:02}:{:02}.{:03} ",
        ms / 3600000 % 24,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    );
    let (thread, level, msg) = if i < 5 {
        let startup = [
            "c.e.api.ApiApplication : Starting ApiApplication using Java 21",
            "o.s.b.w.embedded.tomcat.TomcatWebServer : Tomcat initialized with port 8080 (http)",
            "com.zaxxer.hikari.HikariDataSource : HikariPool-1 - Start completed.",
            "o.s.b.w.embedded.tomcat.TomcatWebServer : Tomcat started on port 8080 (http)",
            "c.e.api.ApiApplication : Started ApiApplication in 2.518 seconds",
        ];
        (
            "main".to_owned(),
            " INFO".green(),
            startup[i as usize].to_owned(),
        )
    } else {
        let request = (i - 5) / 4;
        let path = ROUTES[request as usize % ROUTES.len()];
        let msg = match (i - 5) % 4 {
            0 => format!("o.s.web.servlet.DispatcherServlet : GET \"{path}\""),
            1 => "o.s.w.s.m.m.a.RequestResponseBodyMethodProcessor : Using 'application/json'".into(),
            2 => "o.s.w.s.m.m.a.RequestResponseBodyMethodProcessor : Writing [ApiResponse(status=OK)]".into(),
            _ => "o.s.web.servlet.DispatcherServlet : Completed 200 OK".into(),
        };
        (
            format!("nio-8080-exec-{}", request % 8 + 1),
            "DEBUG".cyan(),
            msg,
        )
    };
    Line::from(vec![
        clock.dim(),
        level,
        format!(" 21480 --- [{thread:>15}] ").dim(),
        msg.into(),
    ])
}

fn cpp(i: u64) -> Line<'static> {
    let modules = [
        "core", "net", "io", "http", "cache", "storage", "rpc", "worker",
    ];
    let files = [
        "config", "context", "metrics", "manager", "service", "factory", "registry", "session",
        "utils", "runner",
    ];
    match i % 84 {
        0 => "cmake --build build --parallel 8".into(),
        1 => "Consolidate compiler generated dependencies of target gateway".into(),
        82 => "[100%] Linking CXX executable bin/gateway"
            .green()
            .bold()
            .into(),
        83 => "[100%] Built target gateway".green().into(),
        step => {
            let n = (step - 2) as usize;
            let module = modules[n / files.len()];
            let file = files[n % files.len()];
            Line::from(vec![
                format!("[{:3}%] ", (n + 1) * 100 / 81).into(),
                format!("Building CXX object CMakeFiles/gateway.dir/src/{module}/{file}.cpp.o")
                    .green(),
            ])
        }
    }
}
