use crate::i18n::I18n;
use crate::MainWindow;

pub fn apply_translations(w: &MainWindow) {
    let t = I18n::get();
    w.set_tr_app_title(format!("{} (GUI)", t.app_title).as_str().into());
    w.set_tr_device_name(t.device_name.as_str().into());
    w.set_tr_status_connected(t.status_connected.as_str().into());
    w.set_tr_status_searching(t.status_searching.as_str().into());
    w.set_tr_display_card_title(t.display_card_title.as_str().into());
    w.set_tr_chip_temp(t.chip_temp.as_str().into());
    w.set_tr_chip_load(t.chip_load.as_str().into());
    w.set_tr_btn_settings(t.btn_settings.as_str().into());
    w.set_tr_settings_title(t.settings_title.as_str().into());
    w.set_tr_btn_back(t.btn_back.as_str().into());
    w.set_tr_setting_display_mode(t.setting_display_mode.as_str().into());
    w.set_tr_mode_temp(t.mode_temp.as_str().into());
    w.set_tr_mode_load(t.mode_load.as_str().into());
    w.set_tr_setting_interval(t.setting_interval.as_str().into());
    w.set_tr_setting_temp_source(t.setting_temp_source.as_str().into());
    w.set_tr_setting_temp_smoothing(t.setting_temp_smoothing.as_str().into());
    w.set_tr_smoothing_off(t.smoothing_off.as_str().into());
    w.set_tr_temp_src_package(t.temp_src_package.as_str().into());
    w.set_tr_temp_src_core0(t.temp_src_core0.as_str().into());
    w.set_tr_temp_src_avg(t.temp_src_avg.as_str().into());
    w.set_tr_temp_src_max(t.temp_src_max.as_str().into());
    w.set_tr_setting_animation(t.setting_animation.as_str().into());
    w.set_tr_anim_disabled(t.anim_disabled.as_str().into());
    w.set_tr_anim_enabled(t.anim_enabled.as_str().into());
    w.set_tr_setting_language(t.setting_language.as_str().into());
    w.set_tr_setting_autostart(t.setting_autostart.as_str().into());
    w.set_tr_autostart_off(t.autostart_off.as_str().into());
    w.set_tr_autostart_on(t.autostart_on.as_str().into());
    w.set_tr_setting_debug(t.setting_debug_title.as_str().into());
    w.set_tr_setting_reset_defaults(t.setting_reset_defaults.as_str().into());
    w.set_tr_open_config_folder(t.setting_open_config.as_str().into());
    w.set_tr_about_title(format!("{} (GUI)", t.about_title).as_str().into());
    w.set_tr_about_desc(t.about_desc.as_str().into());
    w.set_tr_activation_title(t.activation_title.as_str().into());
    w.set_tr_activation_subtitle(t.activation_subtitle.as_str().into());
    #[cfg(windows)]
    {
        w.set_tr_activation_driver_title(t.activation_driver_title.as_str().into());
        w.set_tr_activation_driver_desc(t.activation_driver_desc.as_str().into());
        w.set_tr_activation_driver_btn(t.activation_driver_btn.as_str().into());
        w.set_tr_activation_driver_installed(t.activation_driver_installed.as_str().into());
        w.set_tr_setting_driver_title(t.setting_driver_title.as_str().into());
        w.set_tr_driver_status_active(t.driver_status_active.as_str().into());
        w.set_tr_driver_status_missing(t.driver_status_missing.as_str().into());
        w.set_tr_driver_btn_install(t.driver_btn_install.as_str().into());
    }
    #[cfg(not(windows))]
    {
        w.set_tr_activation_driver_title(t.activation_udev_title.as_str().into());
        w.set_tr_activation_driver_desc(t.activation_udev_desc.as_str().into());
        w.set_tr_activation_driver_btn(t.activation_udev_btn.as_str().into());
        w.set_tr_activation_driver_installed(t.activation_udev_installed.as_str().into());
        w.set_tr_setting_driver_title(t.setting_udev_title.as_str().into());
        w.set_tr_driver_status_active(t.udev_status_active.as_str().into());
        w.set_tr_driver_status_missing(t.udev_status_missing.as_str().into());
        w.set_tr_driver_btn_install(t.udev_btn_install.as_str().into());
    }
    w.set_tr_activation_continue_btn(t.activation_continue_btn.as_str().into());
    w.set_tr_activation_continue_fallback(t.activation_continue_fallback.as_str().into());
}
