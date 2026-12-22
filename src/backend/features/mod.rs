//! 每个应用实例只持有一组业务服务。元数据和缓存管理共享同一个祈愿索引。
use super::core::CoreContext;
use std::sync::Arc;

pub mod account;
pub mod app;
pub mod avatar_property;
pub mod daily_note;
pub mod feedback;
pub mod gacha_log;
pub mod home;
pub mod launch_game;
pub mod metadata;
pub mod settings;
pub mod wiki;

pub struct Services {
    pub ctx: Arc<CoreContext>,
    pub app: Arc<app::AppService>,
    pub settings: Arc<settings::SettingsService>,
    pub metadata: Arc<metadata::MetadataService>,
    pub home: Arc<home::HomeService>,
    pub account: Arc<account::AccountService>,
    pub feedback: Arc<feedback::FeedbackService>,
    pub launch_game: Arc<launch_game::LaunchGameService>,
    pub gacha_log: Arc<gacha_log::GachaLogService>,
    pub daily_note: Arc<daily_note::DailyNoteService>,
    pub avatar_property: Arc<avatar_property::AvatarPropertyService>,
    pub wiki: Arc<wiki::WikiService>,
}

impl Services {
    pub fn new(ctx: CoreContext) -> Self {
        let ctx = Arc::new(ctx);
        let gacha_log = Arc::new(gacha_log::GachaLogService::new(ctx.clone()));
        Self {
            app: Arc::new(app::AppService::new(ctx.clone(), gacha_log.clone())),
            settings: Arc::new(settings::SettingsService::new(ctx.clone())),
            metadata: Arc::new(metadata::MetadataService::new(
                ctx.clone(),
                gacha_log.clone(),
            )),
            home: Arc::new(home::HomeService::new(ctx.clone())),
            account: Arc::new(account::AccountService::new(ctx.clone())),
            feedback: Arc::new(feedback::FeedbackService::new(ctx.clone())),
            launch_game: Arc::new(launch_game::LaunchGameService::new(ctx.clone())),
            daily_note: Arc::new(daily_note::DailyNoteService::new(ctx.clone())),
            avatar_property: Arc::new(avatar_property::AvatarPropertyService::new(ctx.clone())),
            wiki: Arc::new(wiki::WikiService::new(ctx.clone())),
            gacha_log,
            ctx,
        }
    }
}
