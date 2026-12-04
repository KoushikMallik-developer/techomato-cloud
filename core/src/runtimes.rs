//! App types: each one is a Dockerfile template with a language version and install / build / start
//! commands. Empty commands mean "use the default"; the form shows the defaults as placeholders.
use crate::apps::App;
use axum::Json;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct Runtime {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// first one is the default
    pub versions: &'static [&'static str],
    pub port: u16,
    /// form fields this type uses: install, build, start, output, docroot, dockerfile, image
    pub fields: &'static [&'static str],
    pub install: &'static str,
    pub build: &'static str,
    pub start: &'static str,
    pub output: &'static str,
    /// shown under the form: what the build expects
    pub note: &'static str,
}

const NODE_INSTALL: &str = "if [ -f pnpm-lock.yaml ]; then corepack enable && pnpm install --frozen-lockfile; elif [ -f yarn.lock ]; then corepack enable && yarn install --frozen-lockfile; elif [ -f package-lock.json ]; then npm ci; else npm install; fi";
const PY_INSTALL: &str = "if [ -f requirements.txt ]; then pip install -r requirements.txt; elif [ -f pyproject.toml ]; then pip install .; fi";
const JAVA_BUILD: &str = "if [ -f gradlew ]; then chmod +x gradlew && ./gradlew bootJar -x test --no-daemon; elif [ -f mvnw ]; then chmod +x mvnw && ./mvnw -DskipTests package; elif [ -f build.gradle ] || [ -f build.gradle.kts ]; then echo 'Add the Gradle wrapper (gradlew) to the repository' && exit 1; else mvn -DskipTests package; fi";

pub const RUNTIMES: &[Runtime] = &[
    Runtime { id: "node", name: "Node.js", description: "Express, Next.js, NestJS, Nuxt, Remix…", versions: &["24", "22", "20"], port: 3000,
        fields: &["install", "build", "start"], install: NODE_INSTALL, build: "npm run build --if-present", start: "npm start", output: "",
        note: "npm, pnpm or yarn is picked from your lock file. The app must listen on $PORT. To let it shut down cleanly on deploys, start it directly (node server.js) instead of npm start." },
    Runtime { id: "python", name: "Python", description: "Django, FastAPI, Flask…", versions: &["3.12", "3.13", "3.11"], port: 8000,
        fields: &["install", "build", "start"], install: PY_INSTALL, build: "", start: "",
        output: "", note: "Installs requirements.txt or pyproject.toml. Start example: gunicorn mysite.wsgi --bind 0.0.0.0:$PORT  or  uvicorn main:app --host 0.0.0.0 --port $PORT" },
    Runtime { id: "go", name: "Go", description: "Any Go module", versions: &["1.25", "1.24"], port: 8080,
        fields: &["build", "start"], install: "", build: "CGO_ENABLED=0 go build -o /out/app .", start: "/app/app", output: "",
        note: "A custom build command must write the binary to /out/app. The app must listen on $PORT." },
    Runtime { id: "java", name: "Java · Spring Boot", description: "Maven or Gradle, runs the built jar", versions: &["21", "25", "17"], port: 8080,
        fields: &["build", "start"], install: "", build: JAVA_BUILD, start: "java -jar /app/app.jar", output: "",
        note: "Uses mvnw / gradlew when present. The jar from target/ or build/libs/ is run; SERVER_PORT is set for Spring Boot." },
    Runtime { id: "dotnet", name: ".NET · ASP.NET Core", description: "Web APIs, MVC, Blazor Server", versions: &["10.0", "8.0", "9.0"], port: 8080,
        fields: &["build", "start"], install: "", build: "dotnet publish -c Release -o /out", start: "dotnet \"$(cat /app/.entry)\"", output: "",
        note: "Put the .csproj in the root directory (use Root directory for solutions), or set a start command like: dotnet MyApi.dll" },
    Runtime { id: "php", name: "PHP", description: "Laravel, Symfony, WordPress, plain PHP", versions: &["8.3", "8.4", "8.2"], port: 8080,
        fields: &["docroot"], install: "", build: "", start: "", output: "",
        note: "Served by Apache with mod_rewrite. Composer packages are installed when composer.json exists. Laravel: web root folder public" },
    Runtime { id: "ruby", name: "Ruby", description: "Rails, Sinatra, any Rack app", versions: &["3.4", "3.3", "3.2"], port: 3000,
        fields: &["install", "build", "start"], install: "bundle config set without 'development test' && bundle install", build: "",
        start: "if [ -f bin/rails ]; then exec bundle exec rails server -b 0.0.0.0 -p $PORT; else exec bundle exec rackup --host 0.0.0.0 --port $PORT; fi", output: "",
        note: "Rails: set SECRET_KEY_BASE in the variables. Build example: bundle exec rails assets:precompile" },
    Runtime { id: "static", name: "Static site", description: "HTML, or React / Vue / Angular / Svelte builds", versions: &["24", "22"], port: 8080,
        fields: &["build", "output"], install: NODE_INSTALL, build: "", start: "", output: "dist",
        note: "Leave the build command empty for plain HTML. Served by nginx; unknown paths fall back to index.html for single-page apps. The version is the Node.js used for the build." },
    Runtime { id: "dockerfile", name: "Dockerfile", description: "Your own Dockerfile in the repository", versions: &[], port: 8080,
        fields: &["dockerfile"], install: "", build: "", start: "", output: "", note: "Built with docker build from the root directory." },
    Runtime { id: "image", name: "Docker image", description: "A ready image from Docker Hub, GHCR or any registry", versions: &[], port: 8080,
        fields: &["image"], install: "", build: "", start: "", output: "", note: "" },
    Runtime { id: "auto", name: "Auto-detect", description: "Uses a Dockerfile if present, otherwise Buildpacks", versions: &[], port: 8080,
        fields: &[], install: "", build: "", start: "", output: "", note: "Buildpacks detect Node.js, Python, Go, Java, PHP, Ruby and .NET." },
];

pub fn find(id: &str) -> Option<&'static Runtime> { RUNTIMES.iter().find(|r| r.id == id) }

pub async fn list() -> Json<Value> { Json(json!(RUNTIMES)) }

/// Checks the type-specific settings; they end up inside a Dockerfile, so one line each.
pub fn validate(a: &App) -> Result<(), String> {
    let rt = if a.runtime.is_empty() { "auto" } else { a.runtime.as_str() };
    let r = find(rt).ok_or("Unknown app type")?;
    if !a.runtime_version.is_empty() && !r.versions.contains(&a.runtime_version.as_str()) { return Err(format!("{} version must be one of {}", r.name, r.versions.join(", "))); }
    for (label, v) in [("Install command", &a.install_cmd), ("Build command", &a.build_cmd), ("Start command", &a.start_cmd)] {
        if v.contains(['\n', '\r']) { return Err(format!("{label} must be one line (join steps with &&)")); }
    }
    for (label, v) in [("Output folder", &a.output_dir), ("Dockerfile", &a.dockerfile)] {
        if v.starts_with('/') || v.contains("..") || v.contains(['\n', '\r', ' ']) { return Err(format!("{label} must be a folder inside the project")); }
    }
    if rt == "python" && a.start_cmd.trim().is_empty() { return Err("Python apps need a start command, e.g. gunicorn mysite.wsgi --bind 0.0.0.0:$PORT".into()); }
    // these reach docker's own environment, so names it acts on are refused
    let shaped = |k: &str| !k.is_empty() && !k.starts_with(|c: char| c.is_ascii_digit()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if let Some(k) = a.build_env.keys().find(|k| !shaped(k) || crate::cmd::cli_reads(k) || k.to_ascii_uppercase().starts_with("PACK_")) { return Err(format!("Build variable name not allowed: {k}")); }
    Ok(())
}

fn or<'a>(v: &'a str, default: &'a str) -> &'a str { if v.trim().is_empty() { default } else { v.trim() } }

/// A single command is `exec`ed so it replaces the shell and receives the stop signal itself. Left alone: anything
/// compound, and npm / yarn / pnpm, which quit at once on the signal without waiting for the app.
pub fn foreground(cmd: &str) -> String {
    let first = cmd.split_whitespace().next().unwrap_or_default();
    let keep = first.is_empty() || first.contains('=') || cmd.contains([';', '&', '|'])
        || ["exec", "if", "for", "while", "until", "case", "cd", "export", "set", "source", ".", "!", "{", "(", "npm", "yarn", "pnpm"].contains(&first)
        || first.starts_with('(');
    if keep { cmd.to_string() } else { format!("exec {cmd}") }
}

/// The generated Dockerfile for a language type, or None for auto / dockerfile / image.
pub fn dockerfile(a: &App) -> Option<String> {
    let mut df = template(a)?;
    // build variables are declared in the first stage, the one that runs the install and build commands
    let args: String = a.build_env.keys().map(|k| format!("ARG {k}\n")).collect();
    df.insert_str(df.find('\n')? + 1, &args);
    Some(df)
}

fn template(a: &App) -> Option<String> {
    let r = find(&a.runtime)?;
    let v = or(&a.runtime_version, r.versions.first()?);
    let (install, build, start) = (or(&a.install_cmd, r.install), or(&a.build_cmd, r.build), foreground(or(&a.start_cmd, r.start)));
    let run = |cmd: &str| if cmd.is_empty() { String::new() } else { format!("RUN {cmd}\n") };
    let port = a.port;
    Some(match r.id {
        "node" => format!("FROM node:{v}-slim\nWORKDIR /app\nCOPY . .\n{}{}ENV NODE_ENV=production\nCMD {start}\n", run(install), run(build)),
        "python" => format!("FROM python:{v}-slim\nENV PYTHONUNBUFFERED=1 PIP_NO_CACHE_DIR=1 PIP_ROOT_USER_ACTION=ignore\nWORKDIR /app\nCOPY . .\n{}{}CMD {start}\n", run(install), run(build)),
        "go" => format!("FROM golang:{v} AS build\nWORKDIR /src\nCOPY . .\n{}\
            FROM debian:bookworm-slim\nRUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*\n\
            WORKDIR /app\nCOPY --from=build /out/app /app/app\nCMD {start}\n", run(build)),
        "java" => format!("FROM maven:3.9-eclipse-temurin-{v} AS build\nWORKDIR /src\nCOPY . .\n{}\
            RUN mkdir -p /out && cp \"$(ls build/libs/*.jar target/*.jar 2>/dev/null | grep -v -- '-plain' | head -1)\" /out/app.jar\n\
            FROM eclipse-temurin:{v}-jre\nWORKDIR /app\nCOPY --from=build /out/app.jar /app/app.jar\nENV SERVER_PORT={port}\nCMD {start}\n", run(build)),
        "dotnet" => format!("FROM mcr.microsoft.com/dotnet/sdk:{v} AS build\nWORKDIR /src\nCOPY . .\n{}\
            RUN for p in *.csproj; do [ -f \"$p\" ] && echo \"${{p%.csproj}}.dll\" > /out/.entry; done; true\n\
            FROM mcr.microsoft.com/dotnet/aspnet:{v}\nWORKDIR /app\nCOPY --from=build /out .\nENV ASPNETCORE_HTTP_PORTS={port}\nCMD {start}\n", run(build)),
        "php" => {
            let root = or(&a.output_dir, ".");
            format!("FROM php:{v}-apache\n\
                RUN a2enmod rewrite && sed -i 's/Listen 80/Listen {port}/' /etc/apache2/ports.conf && sed -i 's/:80>/:{port}>/' /etc/apache2/sites-available/000-default.conf \
                && sed -ri 's!/var/www/html!/var/www/html/{root}!g' /etc/apache2/sites-available/*.conf \
                && sed -i 's/AllowOverride None/AllowOverride All/' /etc/apache2/apache2.conf \
                && echo 'RedirectMatch 404 /\\.(?!well-known/)' >>/etc/apache2/apache2.conf && docker-php-ext-install pdo_mysql\n\
                COPY --from=composer:2 /usr/bin/composer /usr/bin/composer\nWORKDIR /var/www/html\nCOPY . .\n\
                RUN if [ -f composer.json ]; then apt-get update && apt-get install -y --no-install-recommends git unzip && rm -rf /var/lib/apt/lists/* && composer install --no-dev --optimize-autoloader --no-interaction; fi\n\
                {}RUN chown -R www-data:www-data /var/www/html\n", run(build))
        }
        "ruby" => format!("FROM ruby:{v}-slim\nRUN apt-get update && apt-get install -y --no-install-recommends build-essential git && rm -rf /var/lib/apt/lists/*\n\
            WORKDIR /app\nCOPY . .\n{}{}CMD {start}\n", run(install), run(build)),
        "static" => {
            // trust the Docker network (Traefik) and Cloudflare, so logs show the visitor's address, not the proxy's
            let real_ip: String = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"].iter().chain(crate::dns::CF_V4.iter()).chain(crate::dns::CF_V6.iter())
                .map(|n| format!(" set_real_ip_from {n};\\n")).collect();
            let nginx = format!("RUN printf 'server {{\\n listen {port};\\n root /usr/share/nginx/html;\\n{real_ip} real_ip_header X-Forwarded-For;\\n real_ip_recursive on;\\n location ~ /\\\\.(?!well-known/) {{ deny all; }}\\n location / {{ try_files $uri $uri.html $uri/ /index.html; }}\\n}}\\n' > /etc/nginx/conf.d/default.conf\n");
            if build.is_empty() {
                format!("FROM nginx:alpine\nCOPY . /usr/share/nginx/html\n{nginx}")
            } else {
                let out = or(&a.output_dir, r.output);
                format!("FROM node:{v}-slim AS build\nWORKDIR /src\nCOPY . .\n{}{}FROM nginx:alpine\nCOPY --from=build /src/{out} /usr/share/nginx/html\n{nginx}", run(install), run(build))
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_commands_receive_the_stop_signal() {
        for (cmd, direct) in [("node server.js", true), ("gunicorn app:app --bind 0.0.0.0:$PORT", true), ("dotnet \"$(cat /app/.entry)\"", true),
            // exec would break these, or (package managers) cut the app off at once instead of letting it drain
            ("npm start", false), ("yarn start", false), ("pnpm start", false), ("a && b", false), ("a; b", false), ("a | b", false),
            ("NODE_ENV=x node s.js", false), ("if true; then a; fi", false), ("cd api && node s.js", false), ("exec node s.js", false), ("", false)] {
            assert_eq!(foreground(cmd), if direct { format!("exec {cmd}") } else { cmd.to_string() });
        }
        let a = App { name: "web".into(), runtime: "node".into(), start_cmd: "node server.js".into(), port: 3000, ..Default::default() };
        assert!(dockerfile(&a).unwrap().ends_with("CMD exec node server.js\n"));
    }

    #[test]
    fn build_variables() {
        let mut a = App { name: "web".into(), runtime: "static".into(), port: 8080, build_cmd: "npm run build".into(), ..Default::default() };
        a.build_env.insert("VITE_API_URL".into(), "https://api.example".into());
        let d = dockerfile(&a).unwrap();
        assert!(d.starts_with("FROM node:24-slim AS build\nARG VITE_API_URL\n") && !d.contains("api.example"));
        a.runtime = "node".into();
        assert!(dockerfile(&a).unwrap().starts_with("FROM node:24-slim\nARG VITE_API_URL\n"));
        assert!(validate(&a).is_ok());
        for bad in ["A B", "1X", "A-B", "", "DOCKER_HOST", "PATH", "https_proxy", "PACK_HOME", "pack_home"] {
            a.build_env = [(bad.to_string(), "x".to_string())].into();
            assert!(validate(&a).is_err(), "{bad}");
        }
    }

    #[test]
    fn generated_dockerfiles() {
        let app = |rt: &str| App { name: "web".into(), runtime: rt.into(), port: 3000, ..Default::default() };
        let node = dockerfile(&app("node")).unwrap();
        assert!(node.starts_with("FROM node:24-slim") && node.contains("RUN npm run build --if-present") && node.ends_with("CMD npm start\n"));
        let mut py = app("python");
        py.runtime_version = "3.11".into();
        py.start_cmd = "uvicorn main:app --host 0.0.0.0 --port $PORT".into();
        assert!(validate(&py).is_ok());
        assert!(dockerfile(&py).unwrap().contains("FROM python:3.11-slim"));
        let st = dockerfile(&app("static")).unwrap();
        assert!(st.starts_with("FROM nginx:alpine\nCOPY . /usr/share/nginx/html"));
        assert!(st.contains(" set_real_ip_from 172.16.0.0/12;\\n") && st.contains(" set_real_ip_from 2606:4700::/32;\\n") && st.contains("real_ip_recursive on;"));
        assert!(st.contains("location ~ /\\\\.(?!well-known/) { deny all; }"));
        assert!(dockerfile(&app("php")).unwrap().contains("echo 'RedirectMatch 404 /\\.(?!well-known/)'"));
        assert!(dockerfile(&app("auto")).is_none() && dockerfile(&app("dockerfile")).is_none());
        py.start_cmd = "a\nADD http://x /".into();
        assert!(validate(&py).is_err());
        py.start_cmd = "x".into();
        py.runtime_version = "2.7".into();
        assert!(validate(&py).is_err());
    }
}
