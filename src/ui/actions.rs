use gpui_kit::*;

actions!(
    zzjun4ai_template,
    [
        NavigateTasks,
        NavigateWebDav,
        NavigateUpdater,
        NavigateSettings,
        ToggleSidebar,
        ToggleTheme,
        SyncNow,
        CheckUpdates,
        QuitApp,
    ]
);

pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-1", NavigateTasks, None),
        KeyBinding::new("ctrl-2", NavigateWebDav, None),
        KeyBinding::new("ctrl-3", NavigateUpdater, None),
        KeyBinding::new("ctrl-,", NavigateSettings, None),
        KeyBinding::new("ctrl-b", ToggleSidebar, None),
        KeyBinding::new("ctrl-s", SyncNow, None),
        KeyBinding::new("ctrl-q", QuitApp, None),
    ]);
}
