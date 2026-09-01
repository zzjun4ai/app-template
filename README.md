# Tauri + React Template

A production-grade desktop application template using **Tauri v2**, **React 18**, **TypeScript**, **Vite**, and **Zustand**.

## Stack

| Layer    | Technology                                          |
| -------- | --------------------------------------------------- |
| Desktop  | [Tauri v2](https://v2.tauri.app)                    |
| Frontend | React 18 + TypeScript + Vite + Zustand + React Router |
| Backend  | Rust (anyhow, thiserror, tracing, reqwest, chrono, uuid) |
| Plugins  | shell, dialog, fs, store, notification, clipboard   |

## Project structure

```
├── src/                        # React frontend
│   ├── components/             # Reusable UI components
│   │   ├── GreetButton.tsx
│   │   ├── TodoList.tsx
│   │   └── IpFetcher.tsx
│   ├── pages/                  # Route pages
│   │   └── Home.tsx
│   ├── store/                  # Zustand stores
│   │   └── useCounterStore.ts
│   ├── App.tsx
│   ├── main.tsx
│   └── styles.css
├── src-tauri/                  # Tauri Rust backend
│   ├── src/
│   │   ├── commands/           # Tauri command handlers
│   │   │   ├── mod.rs
│   │   │   ├── greet.rs
│   │   │   ├── todos.rs
│   │   │   └── http.rs
│   │   ├── models/             # Data models
│   │   │   ├── mod.rs
│   │   │   └── todo.rs
│   │   ├── error.rs            # Unified error type
│   │   ├── state.rs            # Application state
│   │   ├── lib.rs              # Plugin registration & app setup
│   │   └── main.rs             # Entry point
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── capabilities/           # Permission declarations
├── .github/workflows/ci.yml
├── .editorconfig
├── .prettierrc
├── eslint.config.js
└── package.json
```

## Prerequisites

- [Node.js](https://nodejs.org/) >= 18
- [Rust](https://www.rust-lang.org/) (latest stable)
- Platform dependencies: see [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

## Getting started

```bash
# Install frontend dependencies
npm install

# Run in development mode (hot-reload)
npm run tauri dev

# Build for production
npm run tauri build

# Lint & type-check
npm run lint
npm run typecheck
```

## Features demonstrated

- **Rust commands** with typed arguments and return values
- **Application state** (`State<AppState>`) shared across commands
- **Structured error handling** via `thiserror` + `serde::Serialize`
- **Async commands** with `reqwest` HTTP client
- **Tauri plugins**: dialog, filesystem, store, notifications, clipboard
- **React Router** for page routing
- **Zustand** for global state management
- **ESLint + Prettier** for frontend code quality
- **GitHub Actions CI** (type-check, lint, build, cargo check)
