use crate::bridge::sync_worker::AppServices;
use crate::core::models::{TaskItem, TaskPriority};
use crate::infra::storage::{delete_task, insert_task, list_tasks, toggle_task};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::badge::Badge;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum TaskFilter {
    #[default]
    All,
    Pending,
    Completed,
}

pub struct TasksView {
    services: AppServices,
    tasks: Vec<TaskItem>,
    filter: TaskFilter,
    query: SharedString,
    new_task_input: Entity<InputState>,
    search_input: Entity<InputState>,
    priority: TaskPriority,
    _subscriptions: Vec<Subscription>,
}

impl TasksView {
    pub fn new(services: AppServices, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_task_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("输入新任务标题，按 Enter 添加…"));
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("筛选任务…"));

        let add_sub = cx.subscribe_in(&new_task_input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.add_task(window, cx);
            }
        });
        let search_sub = cx.subscribe_in(&search_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = state.read(cx).value().to_string().into();
                cx.notify();
            }
        });

        let tasks = list_tasks(&services.paths.db_file()).unwrap_or_default();
        Self {
            services,
            tasks,
            filter: TaskFilter::All,
            query: "".into(),
            new_task_input,
            search_input,
            priority: TaskPriority::Medium,
            _subscriptions: vec![add_sub, search_sub],
        }
    }

    pub fn pending_count(&self) -> usize {
        self.tasks.iter().filter(|t| !t.completed).count()
    }

    fn reload_tasks(&mut self, cx: &mut Context<Self>) {
        self.tasks = list_tasks(&self.services.paths.db_file()).unwrap_or_default();
        cx.notify();
    }

    fn add_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.new_task_input.read(cx).value().trim().to_string();
        if title.is_empty() {
            return;
        }
        match insert_task(&self.services.paths.db_file(), &title, self.priority) {
            Ok(_) => {
                self.new_task_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                self.services.notify_data_changed();
                self.reload_tasks(cx);
            }
            Err(err) => {
                window.push_notification(err.user_message(), cx);
            }
        }
    }

    fn set_completed(
        &mut self,
        id: &str,
        completed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = toggle_task(&self.services.paths.db_file(), id, completed) {
            window.push_notification(err.user_message(), cx);
            return;
        }
        self.services.notify_data_changed();
        self.reload_tasks(cx);
    }

    fn confirm_delete(&mut self, task: TaskItem, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let db_path = self.services.paths.db_file();
        let services = self.services.clone();
        let title = task.title.clone();
        let id = task.id.clone();

        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            let db_path = db_path.clone();
            let services = services.clone();
            let id = id.clone();
            alert
                .title(format!("删除任务“{title}”？"))
                .description("删除后将在下次同步时从云端移除。")
                .confirm()
                .ok_text("删除")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    if delete_task(&db_path, &id).is_ok() {
                        services.notify_data_changed();
                        let _ = this.update(cx, |view, cx| view.reload_tasks(cx));
                    }
                    true
                })
        });
    }

    fn visible_tasks(&self) -> Vec<&TaskItem> {
        let needle = self.query.trim().to_ascii_lowercase();
        self.tasks
            .iter()
            .filter(|t| match self.filter {
                TaskFilter::All => true,
                TaskFilter::Pending => !t.completed,
                TaskFilter::Completed => t.completed,
            })
            .filter(|t| needle.is_empty() || t.title.to_ascii_lowercase().contains(&needle))
            .collect()
    }
}

impl Render for TasksView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visible: Vec<TaskItem> = self.visible_tasks().into_iter().cloned().collect();
        let selected_tab = match self.filter {
            TaskFilter::All => 0,
            TaskFilter::Pending => 1,
            TaskFilter::Completed => 2,
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .p_6()
            .gap_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_lg().font_semibold().child("任务清单"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("演示 SQLite WAL 本地持久化，并在变更后自动触发 WebDAV 防抖上传。"),
                            ),
                    )
                    .child(
                        div()
                            .w_56()
                            .child(Input::new(&self.search_input).cleanable(true).small()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.new_task_input)))
                    .child(
                        Button::new("priority-cycle")
                            .outline()
                            .label(format!("优先级: {}", self.priority.label()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.priority = match this.priority {
                                    TaskPriority::Low => TaskPriority::Medium,
                                    TaskPriority::Medium => TaskPriority::High,
                                    TaskPriority::High => TaskPriority::Low,
                                };
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("add-task-btn")
                            .primary()
                            .icon(IconName::Plus)
                            .label("添加任务")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_task(window, cx);
                            })),
                    ),
            )
            .child(
                TabBar::new("tasks-filter-tabs")
                    .selected_index(selected_tab)
                    .on_click(cx.listener(|this, ix, _, cx| {
                        this.filter = match ix {
                            1 => TaskFilter::Pending,
                            2 => TaskFilter::Completed,
                            _ => TaskFilter::All,
                        };
                        cx.notify();
                    }))
                    .child(Tab::new().label("全部"))
                    .child(Tab::new().label("待办"))
                    .child(Tab::new().label("已完成")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .when(visible.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .py_12()
                                .gap_2()
                                .text_color(cx.theme().muted_foreground)
                                .child(Icon::new(IconName::Inbox).large())
                                .child(div().text_sm().child("当前筛选条件下暂无任务")),
                        )
                    })
                    .children(visible.into_iter().map(|task| {
                        let id_for_toggle = task.id.clone();
                        let task_for_del = task.clone();
                        let row_id = ElementId::Name(format!("task-row-{}", task.id).into());
                        let check_id = ElementId::Name(format!("task-check-{}", task.id).into());
                        let del_id = ElementId::Name(format!("task-del-{}", task.id).into());
                        div()
                            .id(row_id)
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .hover(|s| s.bg(cx.theme().list_hover))
                            .child(
                                Checkbox::new(check_id)
                                    .checked(task.completed)
                                    .on_change(cx.listener(move |this, next, window, cx| {
                                        this.set_completed(&id_for_toggle, *next, window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .when(task.completed, |el| {
                                        el.text_color(cx.theme().muted_foreground).line_through()
                                    })
                                    .child(task.title.clone()),
                            )
                            .child(Badge::new().child(task.priority.label()))
                            .child(
                                Button::new(del_id)
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Delete)
                                    .tooltip("删除任务")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.confirm_delete(task_for_del.clone(), window, cx);
                                    })),
                            )
                    })),
            )
    }
}
