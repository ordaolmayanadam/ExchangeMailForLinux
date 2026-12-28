# Çekirdek eşleşme tablosu (Aşama 2–3)

C#'taki (`D:\dev\code\ExchangeMail`, `deneme/duzen`, `96d1e71`) `src/ExchangeMail.Core/ViewModels` ve yardımcı sınıflarının bu aşamada taşınan her genel üyesi, Rust karşılığı ve onu sınayan testler; ardından C# test dosyalarının her testi ve Rust karşılığı ya da taşınmama gerekçesi. Yollar `crates/` altındadır: `core/` = `postaci-core/src/`, `app/` = `postaci-app/src/`, `demo/` = `postaci-demo/src/`. EWS istemcisinin eşleşmesi ayrıca `docs/ews-eslesme.md`'de.

Gerekçeler: **XAML'e özgü** (WinUI'nin stil adı, Segoe simgesi, koleksiyon aynalaması gibi Dioxus'ta karşılığı olmayan şeyler; görünüş `--demo` önizlemesiyle denetlenir), **Aşama N** (o aşamanın işi; tasarım belgesi bölüm 9), **Görev N kararı** (Aşama 2 planını uygularken verilen, kayıtlı karar).

## Görünüm modelleri ve yardımcılar

### `AccessibleText.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `Join()` | XAML'e özgü (ekran okuyucu adı parçalarını birleştirir; Dioxus'ta `aria-label` metni çekirdekte hazır gelir, örn. `MessageItemViewModel::accessible_name()`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `read_message_without_flags_reads_only_what_the_row_shows` |

### `AccountSettings.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `AccountSettings` | `AccountSettings` (`core/settings.rs`) | `core/settings.rs`: `settings_round_trip_through_json`, `settings_never_contain_the_password` |
| `AccountSettings.Email` | `email` (`core/settings.rs`) | `core/settings.rs`: `a_windows_settings_file_with_use_windows_auth_still_loads`, `a_broken_settings_file_gives_empty_settings`, `effective_user_name_falls_back_to_email`; `core/login.rs`: `the_server_address_is_open_only_when_one_was_saved`, `connect_finds_the_server_with_autodiscover_then_signs_in`, `saved_settings_with_a_remembered_password_connect_on_their_own` |
| `AccountSettings.UserName` | `user_name` (`core/settings.rs`) | `core/settings.rs`: `a_broken_settings_file_gives_empty_settings`, `effective_user_name_falls_back_to_email`; `core/login.rs`: `an_empty_user_name_shows_the_address_it_stands_for` |
| `AccountSettings.EwsUrl` | `AccountSettings::ews_url` (`core/settings.rs`) | `core/settings.rs`: `settings_round_trip_through_json`; `core/login.rs`: `the_server_address_is_open_only_when_one_was_saved` |
| `AccountSettings.UseWindowsAuth` | yok: Kerberos/Windows oturumu taşınmadı (Görev 4 kararı); eski dosyadaki alan okunur, yok sayılır | `core/settings.rs`: `a_windows_settings_file_with_use_windows_auth_still_loads` |
| `AccountSettings.RememberPassword` | `remember_password` (`core/settings.rs`) | `core/settings.rs`: `a_windows_settings_file_with_use_windows_auth_still_loads`; `core/login.rs`: `an_unavailable_keyring_disables_remember_with_its_reason` |
| `AccountSettings.EffectiveUserName` | `effective_user_name()` (`core/settings.rs`) | `core/settings.rs`: `a_broken_settings_file_gives_empty_settings`, `effective_user_name_falls_back_to_email` |
| `AccountSettings.CreateCredentials()` | `postaci_ews::http::Credentials` uygulamada kurulur (`app/session.rs`) | `postaci-ews/tests/http_transport.rs`: `ntlm_handshake_happens_on_one_connection`, `password_is_not_in_debug_output` |
| `StartupState` | `StartupState` (`core/startup.rs`) | `core/startup.rs`: `a_file_turned_off_by_the_desktop_reads_as_off` |
| `IStartupService` | `trait StartupService` (`core/startup.rs`); Linux'ta `Autostart` (`app/desktop/autostart.rs`, `~/.config/autostart/postaci.desktop`) | `core/settings_view_tests.rs`: `start_at_login_is_applied_through_its_service`; `app/desktop/autostart.rs`: `turning_on_writes_the_file_and_off_removes_it`, `a_folder_that_cannot_be_written_says_why` |
| `ICredentialStore` | `trait CredentialStore` (`core/settings.rs`); sistem anahtarlığı `app/keyring_store.rs` | `core/login.rs`: `connect_with_remember_saves_the_password_only_in_the_store` |
| `MemoryCredentialStore` | `MemoryCredentialStore` (`core/settings.rs`) | `core/settings.rs`: `memory_store_saves_and_removes` |
| `MemoryCredentialStore.GetPassword()` | `CredentialStore::get_password` (`core/settings.rs`) | `core/settings.rs`: `memory_store_saves_and_removes` |
| `MemoryCredentialStore.SavePassword()` | `CredentialStore::save_password` (`core/settings.rs`) | `core/settings.rs`: `memory_store_saves_and_removes` |
| `MemoryCredentialStore.RemovePassword()` | `CredentialStore::remove_password` (`core/settings.rs`) | `core/settings.rs`: `memory_store_saves_and_removes` |
| `SettingsStore` | `SettingsStore` (`core/settings.rs`) | `core/settings.rs`: `settings_round_trip_through_json`, `a_broken_settings_file_gives_empty_settings`, `settings_never_contain_the_password` |
| `SettingsStore.Exists` | `exists()` (`core/settings.rs`) | `core/settings.rs`: `settings_round_trip_through_json`; `core/login.rs`: `a_password_refused_by_the_mailbox_is_shown_under_the_password_field` |
| `SettingsStore.Load()` | `load()` (`core/settings.rs`) | `core/settings.rs`: `settings_round_trip_through_json`, `a_windows_settings_file_with_use_windows_auth_still_loads`, `a_broken_settings_file_gives_empty_settings`; `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in`, `an_unavailable_keyring_disables_remember_with_its_reason` |
| `SettingsStore.Save()` | `save()` (`core/settings.rs`) | `core/settings.rs`: `settings_round_trip_through_json`, `a_broken_settings_file_gives_empty_settings`, `memory_store_saves_and_removes`; `core/login.rs`: `the_server_address_is_open_only_when_one_was_saved`, `connect_with_remember_saves_the_password_only_in_the_store`, `saved_settings_with_a_remembered_password_connect_on_their_own` |
| `SettingsStore.DeleteAccount()` | `delete_account()` (`core/settings.rs`) | `core/settings.rs`: `settings_round_trip_through_json` |
| `SettingsStore.LoadPreferences()` | `load_preferences()` (`core/settings.rs`) | `core/settings.rs`: `a_broken_settings_file_gives_empty_settings`, `preferences_round_trip_with_enum_names` |
| `SettingsStore.SavePreferences()` | `save_preferences()` (`core/settings.rs`) | `core/settings.rs`: `a_broken_settings_file_gives_empty_settings`, `preferences_round_trip_with_enum_names`, `settings_never_contain_the_password` |
| `MailSession` | `MailSession` (`core/session.rs`) | `core/session.rs`: `the_session_routes_requests_to_the_mailbox` |
| `MailSession.Client` | `client` (`core/session.rs`) | `core/session.rs`: `the_session_routes_requests_to_the_mailbox` |
| `MailSession.Account` | `MailSession::account` (`core/session.rs`) | `core/session.rs`: `the_session_routes_requests_to_the_mailbox` |
| `MailSession.Preferences` | `MailSession::preferences` (`core/session.rs`) | `core/mail/main.rs`: `subfolders_hide_and_show_and_the_choice_is_kept` |
| `MailSession.Photos` | `photos` (`core/session.rs`) | `core/session.rs`: `a_photo_is_looked_up_once_per_address`, `no_lookup_for_what_is_not_an_address` |
| `MailSession.Dispose()` | `Drop` (istemci ve bağlantılar oturumla birlikte bırakılır) | — (Rust dilinin kendisi; ayrı test gerekmez) |

### `AppInfo.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `AppInfo` | `app_info` modülü: `NAME`, `ID`, `VERSION` (`core/app_info.rs`) | `core/app_info.rs`: `the_name_and_id` |
| `AppInfo.Name` | `const NAME` (`core/app_info.rs`) | `core/app_info.rs`: `the_name_and_id` |
| `AppInfo.Id` | `const ID` (`core/app_info.rs`) | `core/app_info.rs`: `the_name_and_id` |
| `AppInfo.LegacyId` | yok: Linux'ta önceki sürüm yok (Görev 3 kararı) | — (bu aşamada yok) |
| `AppInfo.DataDirectory` | `paths::Dirs` (`config_dir`, `state_dir`, `cache_dir`; XDG) (`core/paths.rs`) | `core/paths.rs`: `xdg_folders_come_first`, `without_xdg_the_home_folders_are_used`, `postaci_home_holds_everything` |
| `AppInfo.EarlierDataDirectories` | yok: Linux'ta önceki sürüm yok (Görev 3 kararı) | — (bu aşamada yok) |
| `AppInfo.UseDataDirectory()` | `POSTACI_HOME` ortam değişkeni, `paths::dirs_from` (`core/paths.rs`) | `core/paths.rs`: `postaci_home_holds_everything` |
| `AppInfo.MigrateEarlierData()` | yok: Linux'ta önceki sürüm yok (Görev 3 kararı) | — (bu aşamada yok) |

### `AttachmentReminder.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `AttachmentReminder.Find()` | `compose::reminder::find()` (`core/compose/reminder.rs`) | `core/compose/reminder.rs`: `finds_the_words`, `ignores_other_words`, `the_subject_counts`, `the_quoted_original_does_not_count`, `the_signature_does_not_count` |
| `AttachmentChoice` | `AttachmentChoice` (`core/compose/reminder.rs`); soru `app/compose/view.rs` `ChoiceDialog` | `core/compose/view_model.rs`: `cancel_keeps_the_message`, `add_attachment_asks_the_window_and_does_not_send`, `send_anyway_sends` |

### `AutoReplyViewModel.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `AutoReplyViewModel` | `AutoReplyViewModel` (`core/auto_reply.rs`): şerit, Kapat ve ayarlar sayfasındaki form | `core/auto_reply.rs`: `the_banner_shows_while_replies_go_out_and_says_until_when`, `no_banner_when_replies_are_off_or_their_time_is_over`, `turning_off_from_the_banner_disables_auto_reply_and_hides_the_banner` |
| `AutoReplyViewModel.IsScheduled` | `AutoReplyForm.is_scheduled` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_range_is_filled_only_when_scheduled`, `save_sends_state_times_html_and_audience` |
| `AutoReplyViewModel.StartTime` | `AutoReplyForm.start_date`, `start_time` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_form_starts_today_and_ends_tomorrow_at_nine`, `save_checks_dates_order_and_the_internal_text` |
| `AutoReplyViewModel.EndDate` | `AutoReplyForm.end_date` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_form_starts_today_and_ends_tomorrow_at_nine`, `save_checks_dates_order_and_the_internal_text` |
| `AutoReplyViewModel.EndTime` | `AutoReplyForm.end_time` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_form_starts_today_and_ends_tomorrow_at_nine` |
| `AutoReplyViewModel.InternalMessage` | `AutoReplyForm.internal_message` (düz metin; kaydederken HTML) (`core/auto_reply.rs`) | `core/auto_reply.rs`: `loading_fills_the_form_as_plain_text`, `save_sends_state_times_html_and_audience` |
| `AutoReplyViewModel.ReplyToExternal` | `AutoReplyForm.reply_to_external`, `external_audience_index` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `save_sends_state_times_html_and_audience` |
| `AutoReplyViewModel.ExternalMessage` | `AutoReplyForm.external_message` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `loading_fills_the_form_as_plain_text` |
| `AutoReplyViewModel.IsBusy` | `AutoReplyState.is_busy` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `save_sends_state_times_html_and_audience` |
| `AutoReplyViewModel.InfoMessage` | `info_message` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `turning_off_from_the_banner_disables_auto_reply_and_hides_the_banner` |
| `AutoReplyViewModel.IsActive` | `is_active` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_banner_shows_while_replies_go_out_and_says_until_when`, `turning_off_from_the_banner_disables_auto_reply_and_hides_the_banner` |
| `AutoReplyViewModel.ServerState` | `AutoReplyState.server_state` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `loading_fills_the_form_as_plain_text` |
| `AutoReplyViewModel.CanEditSchedule` | `AutoReplyForm.is_enabled`; ayarlar sayfasında aralık anahtarı ona bağlı (`app/settings/auto_replies.rs`) (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_range_is_filled_only_when_scheduled`; `postaci-app/src/lib.rs`: `settings_page::the_range_opens_with_its_switch` |
| `AutoReplyViewModel.CanEditExternal` | `AutoReplyForm.is_enabled` (`app/settings/auto_replies.rs`) (`core/auto_reply.rs`) | `core/auto_reply.rs`: `turning_a_switch_back_leaves_nothing_to_save` |
| `AutoReplyViewModel.HasChanges` | `AutoReplyState::has_changes()`, `can_save()` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `turning_a_switch_back_leaves_nothing_to_save`, `a_saved_form_has_nothing_to_save_and_says_saved`; `postaci-app/src/lib.rs`: `settings_page::save_is_off_without_a_change`, `unsaved_changes_say_so` |
| `AutoReplyViewModel.StatusText` | `status_text()`, `status()` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_status_says_until_or_starts_or_ended`, `the_auto_reply_switch_does_not_repeat_on_or_off` |
| `AutoReplyViewModel.CopyInternalReply` | `copy_internal_reply()` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `copy_internal_reply_copies` |
| `AutoReplyViewModel.LoadAsync()` | `load()` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `the_banner_shows_while_replies_go_out_and_says_until_when`, `no_banner_when_replies_are_off_or_their_time_is_over`, `turning_off_from_the_banner_disables_auto_reply_and_hides_the_banner` |
| `AutoReplyViewModel.SaveAsync` | `save()` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `save_before_a_load_loads_first`, `what_was_typed_after_a_failed_load_is_what_saving_sends`, `an_edit_made_while_loading_is_kept` (C#'tan farklı), `save_checks_dates_order_and_the_internal_text`, `save_sends_state_times_html_and_audience`, `a_saved_form_has_nothing_to_save_and_says_saved`, `turning_off_from_the_form_says_turned_off`, `a_failed_save_keeps_what_was_typed` |
| `AutoReplyViewModel.TurnOffAsync` | `turn_off()` (`core/auto_reply.rs`) | `core/auto_reply.rs`: `turning_off_from_the_banner_disables_auto_reply_and_hides_the_banner` |

### `AvatarColor.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `AvatarColor` | `format::avatar` modülü (`core/format/avatar.rs`) | `core/format/avatar.rs`: `the_color_matches_the_windows_version`, `there_are_six_light_colors`, `initials_colors_follow_the_theme` |
| `AvatarColor.Count` | `const COUNT` (`core/format/avatar.rs`) | `core/format/avatar.rs`: `a_person_keeps_one_initials_color_whatever_the_case`, `initials_colors_follow_the_theme` |
| `AvatarColor.LightColors` | `const LIGHT_COLORS` (`core/format/avatar.rs`) | `core/format/avatar.rs`: `there_are_six_light_colors` |
| `AvatarColor.Initials()` | `initials()` (`core/format/avatar.rs`) | `core/format/avatar.rs`: `a_person_keeps_one_initials_color_whatever_the_case`, `initials_are_the_first_and_last_words_first_letters`, `turkish_initials_keep_the_dotted_capital` |
| `AvatarColor.Index()` | `color_index()` (`core/format/avatar.rs`) | `core/format/avatar.rs`: `a_person_keeps_one_initials_color_whatever_the_case`, `the_color_matches_the_windows_version` |

### `CalendarViewModel.cs` (Aşama 4a)

| C# üyesi | Rust | Testler |
|---|---|---|
| `CalendarRange`, `RecurrenceScope` | `CalendarRange` (`core/calendar/month.rs`), `RecurrenceScope` (`core/calendar/view_model.rs`) | `core/calendar/month.rs`: `a_day_and_a_month_range`, `the_week_starts_on_the_cultures_first_day` |
| `Events`, `Days`, `IsGridMode`, `IsListMode`, `DayCount`, `IsEmpty`, `HasDetail` | `CalendarState::{events, days(), is_grid_mode(), day_count(), is_empty(), detail}` (`core/calendar/view_model.rs`) | `core/calendar/entry.rs`: `an_entry_before_the_range_is_listed_under_the_first_day`; `core/calendar/view_model.rs`: `the_range_text_names_the_day_the_week_or_the_month` |
| `RangeText`, `TodayCommand`, `PreviousCommand`, `NextCommand`, `RangeIndex`, `RefreshCommand` | `range_text()`, `go_to_today()`, `previous()`, `next()`, `set_range()`, `refresh()` | `core/calendar/view_model.rs`: `previous_next_and_today_move_by_the_range`, `the_range_text_names_the_day_the_week_or_the_month` |
| `InitializeAsync`, `LoadAsync` | `initialize()`, `load()` (nesil sayacı: son istenen hafta kazanır) | `core/calendar/view_model.rs`: `the_first_open_loads_this_week_once`, `the_last_week_asked_for_wins`, `a_failed_load_says_so_and_can_be_dismissed` |
| `SelectedEvent`, `Detail` | `select()`, `close_detail()`, `CalendarState::{selected, detail}` | `core/calendar/view_model.rs`: `selecting_reads_the_details_and_the_newest_selection_wins` |
| `BackgroundRefreshAsync`, `ConcernsCalendarAsync` | `background_refresh()`, `concerns_calendar()` | `core/calendar/view_model.rs`: `an_event_added_elsewhere_shows_up_at_the_next_check`, `nothing_is_redrawn_when_nothing_changed`, `nothing_is_read_before_the_calendar_was_opened`, `only_changes_in_the_calendar_folder_concern_it` |
| `FindBusyDaysAsync` | `show_month()`, `previous_month()`, `next_month()`, `CalendarState::busy_days` | `core/calendar/view_model.rs`: `the_small_month_reads_each_month_once_and_a_failure_is_tried_again`, `the_loaded_range_refreshes_its_busy_days`, `moving_the_agenda_into_another_month_reads_that_months_busy_days` |
| `ShowEventAsync` | `show_event()` | `core/calendar/view_model.rs`: `showing_an_event_goes_to_its_day_and_selects_it` |
| `DeleteCommand`, `ConfirmAsync`, `AskScopeAsync`, `Undo` | `delete()`, `set_confirm()`, `set_ask_scope()`, `undo()`, `dismiss_undo()` | `core/calendar/view_model.rs`: `cancelling_the_scope_question_deletes_nothing`, `choosing_the_occurrence_deletes_only_that_occurrence`, `cancelling_a_recurring_meeting_series_removes_every_occurrence`, `the_undo_offer_closes_by_itself`, `undo_moves_the_event_back_by_its_new_id`, `a_double_click_on_delete_deletes_once_and_shows_no_error` |
| `RespondCommand` | `respond()` | `core/calendar/view_model.rs`: `answering_reloads_and_says_what_was_sent`, `an_answer_already_given_is_not_sent_again`, `a_failed_answer_shows_and_the_buttons_keep_the_answer_that_holds`, `a_double_click_on_an_answer_sends_one_answer` (C# `AsyncRelayCommand` bir seferde bir kez çalışır: `CalendarState::is_acting`) |
| `DownloadAttachmentAsync` | `download_attachment()`; kaydetme `app/mail/attachments.rs` `save_as_with` | — (dosya seçici; elle) |
| Şifre reddi | `notices()` → `CalendarNotice::PasswordRefused` | `core/calendar/view_model.rs`: `a_refused_password_is_told_once_and_nothing_more_is_sent` |
| `CreateAsync`, `UpdateAsync`, `MoveAsync`, `ResizeAsync`, `EditRequested`, `IsBusy`, `GetAvailabilityAsync`, `SuggestAttendeesAsync`, `FindNameAsync`, `FindNamesAsync`, `AccountEmail` | `create()`, `update()`, `move_event()`, `resize_event()`, `begin_edit()` (C#'taki `EditRequested` olayı yerine düzenlenecek ayrıntıyı döndürür; diyaloğu `app/calendar/appointment.rs` `Editor` açar), `set_dragging()`, `availability()`, `suggest_attendees()`, `find_name()`, `find_names()`, `account_email()` | `core/calendar/view_model.rs`: `an_update_writes_only_what_changed`, `a_write_waits_for_the_one_under_way`, `availability_asks_for_the_user_first_once`; `demo/calendar_tests.rs`: aşağıdaki `CalendarEditingTests`, `CalendarSyncTests` ve `DeleteUndoTests` satırları |
| `CalendarDay.Header` | `CalendarEntry::day_header()` (`core/calendar/entry.rs`) | `core/calendar/entry.rs`: `an_entry_reads_its_times_and_answer` |
| `CalendarEntryViewModel` (`TimeText`, `StartText`, `Subject`, `RestingOpacity`, `ChipOpacity`, `Location`, `ResponseText`, `HasResponsePill`, `HasResponseLine`, `AccessibleName`, `CanEdit`, `Status`) | `CalendarEntry` (`core/calendar/entry.rs`) | `core/calendar/entry.rs`: `an_entry_reads_its_times_and_answer`, `a_cancelled_entry_says_so_and_fades`, `a_cancelled_subject_that_already_says_so_is_not_prefixed_again` |
| `ResponsePillStyle`, `ResponseDotStyle` | `list::attendance_class()` (`app/calendar/list.rs`), `.att-dot.*` | `app/lib.rs`: `every_attendance_kind_has_its_colors` |
| `CalendarDetailViewModel` (`JoinUrl`, `JoinTooltip`, `IsSeries`, `CanEdit`, `CanRespond`, `CanDelete`, `MonthText`, `DayText`, `WhenText`, `DurationText`, `RelativeDayText`, `PlaceText`, `Status`, kart üyeleri, `Body`) | `CalendarDetail` (`core/calendar/entry.rs`); bölme `app/calendar/detail.rs` | `core/calendar/entry.rs`: `a_plain_appointment_has_no_card` … `a_line_divides_the_people_from_the_files`, `only_your_own_events_your_meetings_and_cancelled_ones_can_be_deleted`, `the_join_tooltip_names_the_server`, `a_description_counts_when_it_has_text_or_a_picture`; `app/calendar/detail.rs`: `the_invitation_body_goes_through_the_message_frame` |
| Izgara yerleşimi (`WeekGridView`) | `layout_day()`, `all_day_indices()`, `block_text()`, `now_line_top()` (`core/calendar/layout.rs`); `app/calendar/grid.rs` | `core/calendar/layout.rs`: hepsi; `app/calendar/grid.rs`: `a_block_is_placed_by_its_layout`; `calendar_probe`: `a_block_sits_at_its_time` |

### `ColorSet.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `ColorSetValues` | `Palette` açık/koyu değer tabloları, `Palette::values(dark)` (`core/theme.rs`) | `core/theme.rs`: `css_variables_name_every_key`, `a_palette_from_windows_with_only_nine_keys_opens` |
| `ColorSetValues.Status()` | `--status-busy` … `--status-cancelled` palet anahtarları (`core/theme.rs`); takvimde `.blk.*`, `.al-strip.*` (`app/assets/app.css`) | `app/lib.rs`: `blocks_take_a_light_tint_of_their_status` |
| `ColorSetValues.Get()` | `Palette::get(dark, key)` (`core/theme/mod.rs`) | `core/theme/mod.rs`: `keys_and_get_with` |
| `ColorSetValues.With()` | `Palette::with(dark, key, value)` (`core/theme/mod.rs`) | `core/theme/mod.rs`: `keys_and_get_with`, `accent_on_one_theme_only` |
| `ColorSet` | `Palette`, `parse()` (`core/theme.rs`) | `core/theme.rs`: `a_palette_from_windows_with_only_nine_keys_opens`, `unknown_palette_keys_are_ignored`, `a_bad_color_names_its_key`, `a_broken_file_is_an_error` |
| `ColorSet.Keys` | `const KEYS` (`core/theme.rs`) | `core/theme.rs`: `shared_nine_keys_stay_rrggbb`, `a_palette_from_windows_with_only_nine_keys_opens`, `unknown_palette_keys_are_ignored` |
| `ColorSet.BuiltIns` | `builtin()`: Buzul, Lagün, Kehribar, Grafit (`core/theme.rs`) | `core/theme.rs`: `the_built_in_sets_are_buzul_lagun_kehribar_grafit` |
| `ColorSet.Default` | `default_palette()` (`core/theme.rs`) | `core/theme.rs`: `the_built_in_sets_are_buzul_lagun_kehribar_grafit`, `shared_nine_keys_stay_rrggbb` |
| `ColorSet.IsBuiltIn` | `Palette::is_built_in()` (`core/theme/mod.rs`) | `core/theme/editor.rs`: `delete_hidden_for_built_ins_and_returns_to_buzul` |
| `ColorSet.Values()` | `Palette::values(dark)` (`core/theme.rs`) | `core/theme.rs`: `css_variables_name_every_key` |
| `ColorSet.Parse()` | `parse()` (`core/theme.rs`) | `core/theme.rs`: `shared_nine_keys_stay_rrggbb`, `a_palette_from_windows_with_only_nine_keys_opens`, `unknown_palette_keys_are_ignored` |
| `ColorSet.ToJson()` | `Palette::to_json()` (`core/theme/mod.rs`) | `core/theme/mod.rs`: `json_round_trips` |

### `ComposeViewModel.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `ComposeViewModel(session, mode, original)` | `ComposeViewModel::new(session, ComposeTarget)` (`core/compose/view_model.rs`) | `core/compose/view_model.rs`: `reply_all_prefill_excludes_own_address_and_prefixes_subject`, `new_message_starts_with_html_signature_or_converted_legacy_signature` |
| `ForDraft()` | `for_draft()` | `core/compose/view_model.rs`: `editing_a_draft_prefills_fields_and_existing_attachments` |
| `Mode`, `IsEditingDraft` | `ComposeState::{mode, is_editing_draft}` | `core/compose/view_model.rs`: `reply_all_prefill_excludes_own_address_and_prefixes_subject`, `editing_a_draft_prefills_fields_and_existing_attachments` |
| `WindowTitle` | `ComposeState::window_title()`; pencere başlığı `app/compose/window.rs` | `core/compose/view_model.rs`: `the_window_title_follows_the_subject`, `editing_a_draft_prefills_fields_and_existing_attachments` |
| `IsResponse`, `OriginalSummary`, `IsLoadingOriginal` | `ComposeState::{is_response, original_summary, is_loading_original}` | `core/compose/view_model.rs`: `saving_a_reply_loads_the_quoted_original_into_the_editor`, `forward_loads_the_original_with_images_and_attachments_into_the_editor`; gerçek pencere: `compose_probe -- reply` |
| `InitialHtml` | `initial_html()` | `core/compose/view_model.rs`: `new_message_starts_with_html_signature_or_converted_legacy_signature`, `editing_a_draft_prefills_fields_and_existing_attachments` |
| `ReadBodyHtmlAsync` | `set_read_body(BodyReaderFn)`; uygulamada `EditorHandle::get_html` (`app/compose/view.rs`) | `core/compose/view_model.rs`: `compose_saves_once_then_updates_the_same_draft` |
| `To`, `Cc`, `Bcc` | `ComposeState::{to, cc, bcc}`, `set_to()`, `set_cc()`, `set_bcc()` | `core/compose/view_model.rs`: `typed_recipients_subject_or_importance_count_as_changes_to_ask_about`, `cc_and_bcc_rows_show_when_chosen_or_filled` |
| `ShowCc`, `ShowBcc`, `OffersCopies`, `OffersBothCopies` | `show_cc()`, `show_bcc()`, `ComposeState::{show_cc, show_bcc, offers_copies(), offers_both_copies()}` | `core/compose/view_model.rs`: `cc_and_bcc_rows_show_when_chosen_or_filled` |
| `CheckRecipients` | `set_check_recipients()` (800 ms bekleme) | `core/compose/view_model.rs`: `typing_asks_for_warnings_once_it_pauses` |
| `MailTips`, `HasMailTips`, `MailTipsText`, `RecipientMarks` | `ComposeState::{mail_tips, recipient_marks, mail_tips_text()}` | `core/compose/view_model.rs`: `shows_the_warnings_for_the_recipients`; gerçek pencere: `compose_probe` `auto_reply_warns` |
| `RefreshMailTipsAsync()` | `refresh_mail_tips()` | `core/compose/view_model.rs`: `shows_the_warnings_for_the_recipients`, `the_same_recipients_are_not_asked_again`, `no_recipients_no_warnings_and_errors_stay_quiet` |
| `Client`, `AccountEmail` | `session()` (`MailSession::client`, `account.email`) | `core/compose/view_model.rs`: `reply_all_prefill_excludes_own_address_and_prefixes_subject` |
| `Subject`, `IsHighImportance` | `ComposeState::{subject, is_high_importance}`, `set_subject()`, `set_high_importance()` | `core/compose/view_model.rs`: `typed_recipients_subject_or_importance_count_as_changes_to_ask_about`, `the_window_title_follows_the_subject` |
| `IsBusy`, `CanSubmit()` | `ComposeState::is_busy`; `can_close()` (Linux: gönderme ya da kaydetme sürerken pencere kapanmaz) | `core/compose/view_model.rs`: `closing_while_a_send_is_under_way_is_refused_and_keeps_the_draft`, `a_failed_send_can_be_tried_again`; `app/compose/window.rs`: `closing_asks_only_when_something_would_be_lost_and_waits_while_busy` |
| `ErrorMessage`, `InfoMessage` | `ComposeState::{error_message, info_message}`; hata şeridinin kapatılması `dismiss_error()` | `core/compose/view_model.rs`: `a_shown_error_can_be_put_away`, `draft_saved_time_uses_the_session_clock` |
| `Attachments`, `ExistingAttachments` | `ComposeState::{attachments, existing_attachments}` | `core/compose/view_model.rs`: `the_attachment_area_shows_only_with_something_in_it`, `editing_a_draft_prefills_fields_and_existing_attachments` |
| `HasAttachmentChanges`, `HasFieldChanges`, `MarkFieldsSaved()` | `has_attachment_changes()`, `has_field_changes()`, `mark_fields_saved()` | `core/compose/view_model.rs`: `typed_recipients_subject_or_importance_count_as_changes_to_ask_about`, `saving_the_draft_makes_the_fields_unchanged_again` |
| `ShowsAttachmentArea`, `HasAnyAttachments`, `AttachmentsSizeText`, `AttachmentsHeader` | `ComposeState::{shows_attachment_area(), has_any_attachments(), attachments_size_text(), attachments_header()}` | `core/compose/view_model.rs`: `the_attachment_area_shows_only_with_something_in_it`, `a_reply_shows_the_area_to_offer_the_originals_files` |
| `HasExistingAttachments`, `HasNewAttachments` | XAML'e özgü (görünüm iki listeyi doğrudan çizer, `app/compose/view.rs`) | doğrudan test yok — görünüm; önizleme `preview -- compose … attachments` |
| `AskAttachmentAsync`, `AttachRequested` | `set_ask_attachment(AskAttachmentFn)`, `ComposeEvent::AttachRequested` | `core/compose/view_model.rs`: `add_attachment_asks_the_window_and_does_not_send`, `not_asked_with_an_attachment_or_when_turned_off` |
| `ConfirmAsync` | `set_confirm(ConfirmFn)` | `core/compose/view_model.rs`: `sending_without_a_subject_asks_first` |
| `Sent`, `DraftSaved`, `BodyReplaced` | `ComposeEvent::{Sent, DraftSaved, BodyReplaced, PasswordRefused}` (`events()`) | `core/compose/view_model.rs`: `compose_saves_once_then_updates_the_same_draft`, `saving_a_reply_loads_the_quoted_original_into_the_editor`; `core/mail/main.rs`: `a_refused_password_while_sending_signs_out_once` |
| `AddAttachment()` | `add_attachment()`; okunamayan dosya `attach_failed()`; yapıştırılan resim `picture()` (10 MB üstü dosya eki olur) | `core/compose/view_model.rs`: `the_attachment_area_shows_only_with_something_in_it`, `an_unreadable_file_is_reported_by_name`, `a_picture_over_ten_megabytes_goes_as_a_file` |
| `RemoveAttachmentCommand`, `RemoveExistingAttachmentCommand` | `remove_attachment(index)`, `remove_existing_attachment(id)` | `core/compose/view_model.rs`: `the_attachment_area_shows_only_with_something_in_it`, `editing_a_draft_prefills_fields_and_existing_attachments`, `a_picture_is_attached_once_and_removed_from_the_draft_with_its_image` |
| `CanAddOriginalAttachments`, `AddOriginalAttachmentsText`, `AddOriginalAttachmentsCommand` | `ComposeState::{can_add_original_attachments(), add_original_attachments_text()}`, `add_original_attachments()` | `core/compose/view_model.rs`: `a_reply_shows_the_area_to_offer_the_originals_files`, `a_reply_can_take_the_original_attachments_along` |
| `SuggestRecipientsAsync()` | `suggest_recipients()` | `core/compose/view_model.rs`: `suggestions_are_asked_for_the_last_name_typed_from_two_letters`; gerçek pencere: `compose_probe` `suggestions_come` |
| `FindNameAsync()` | `find_name()` | `core/compose/view_model.rs`: `a_typed_address_takes_the_directory_name_but_never_its_own_address_as_a_name` |
| `PrepareAsync()` | `prepare()` | `core/compose/view_model.rs`: `saving_a_reply_loads_the_quoted_original_into_the_editor`, `forward_loads_the_original_with_images_and_attachments_into_the_editor` |
| `DiscardAsync()` | `discard()` | `core/compose/view_model.rs`: `discarding_removes_the_automatic_draft_but_a_saved_one_stays`, `closing_while_a_send_is_under_way_is_refused_and_keeps_the_draft` |
| `SendCommand` | `send()` | `core/compose/view_model.rs`: `sending_restores_cid_images_and_the_original_styles`, `a_second_send_while_the_first_is_preparing_is_ignored`; gerçek pencere: `compose_probe` `send_lands_in_sent_items` |
| `SaveDraftCommand` | `save_draft()` (kaydedildiyse `true`: kapatırken "Taslak olarak kaydet" bekler) | `core/compose/view_model.rs`: `compose_saves_once_then_updates_the_same_draft`, `saving_the_draft_makes_the_fields_unchanged_again` |
| `FormatRecipient()` | `recipients::format_recipient()` (`core/compose/recipients.rs`) | `core/compose/recipients.rs`: `text_becomes_pills_and_back`, `a_name_with_a_comma_survives_pills_and_back` |

### `ContactsViewModel.cs` (Aşama 5)

| C# üyesi | Rust | Testler |
|---|---|---|
| `Contacts`, `Groups`, `Selected`, `HasSelection`, `IsLoading`, `HasMore`, `ErrorMessage`, `StatusText` | `ContactsState::{contacts, groups(), selected, selected_item(), is_loading, has_more, error_message, status_text}` (`core/contacts/view_model.rs`) | `core/contacts/view_model.rs`: `your_contacts_load_under_their_letters_with_a_count`, `more_contacts_load_under_the_first_page`, `an_older_page_does_not_move_where_the_next_one_starts` |
| `SourceIndex`, `IsDirectory`, `SearchPlaceholder`, `IsEmpty`, `EmptyText` | `set_source()`, `ContactsState::{source, is_directory(), search_placeholder(), is_empty(), empty_text()}` | `core/contacts/view_model.rs`: `the_directory_says_when_there_are_too_many_to_show`, `the_directory_tab_does_not_keep_the_contact_count`; `postaci-app/src/lib.rs`: `contacts_page::the_directory_has_its_hint_and_no_letters` |
| `SearchText`, `TypingPause`, `MinTypedLetters`, `SearchCommand`, `LoadMoreCommand`, `InitializeAsync` | `set_search_text()` (rehberde yazarken, 400 ms, en az 3 harf), `search()`, `load_more()`, `initialize()` | `core/contacts/view_model.rs`: `the_directory_is_searched_as_you_type_from_three_letters`, `your_own_contacts_are_not_searched_as_you_type`, `a_search_typed_away_leaves_the_list_empty`, `erasing_below_three_letters_while_a_search_runs_ends_the_wait`, `a_first_load_cut_off_runs_again_next_time` |
| `ShowPersonAsync` | `show_person()` | `core/contacts/view_model.rs`: `someone_in_the_list_is_selected_there`, `someone_else_is_looked_up_in_the_directory` |
| `SendMailCommand`, `SendFileCommand`, `ScheduleCommand`, `ComposeRequested`, `SendFileRequested`, `ScheduleRequested` | `selected_mailbox()`, `ContactsState::can_send_mail()`; düğmeler kartın `CardActions`'ına gider (`app/shell.rs` `card_actions`) | `core/contacts/view_model.rs`: `the_actions_ask_for_the_selected_person`, `a_contact_without_an_address_has_no_actions`; `postaci-app/src/lib.rs`: `shell_editor::a_meeting_request_opens_with_the_person_invited` |
| `DeleteCommand`, `Undo`, `AddToContactsCommand` | `delete()`, `undo()`, `dismiss_undo()`, `add_to_contacts()`, `ContactsState::{undo, can_delete(), can_add_to_contacts()}` | `core/contacts/view_model.rs`: `deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected`, `undo_in_the_directory_brings_the_contact_back_without_touching_the_list`, `adding_a_directory_entry_copies_it_into_your_contacts` |
| `EditCommand`, `EditRequested`, `CreateAsync`, `UpdateAsync` | `ContactsState::can_edit()`, `create()`, `update()`; diyalog `app/contacts/dialog.rs` | `core/contacts/view_model.rs`: `a_new_contact_reloads_your_contacts`, `an_update_keeps_the_contact_selected`, `an_edit_saves_the_contact_it_opened_on_after_the_list_changed`, `a_failed_save_says_why` |
| `Client`, `AccountEmail`, `GetPhotoAsync`, `ShowPhotos` | `session()` ve oturumun `DirectoryPhotos`'u | — (yalnız aktarır) |
| `ContactGroup` (`Key`, `HasKey`) | `ContactGroup` (`core/contacts/item.rs`), `groups()` | `core/contacts/item.rs`: `your_contacts_go_under_their_first_letters`, `search_results_have_one_group_without_a_letter`, `turkish_letters_head_their_own_groups_in_alphabet_order` |
| `ContactItemViewModel` (`DisplayName`, `Letter`, `ListSecondLine`, `AccessibleName`, `AvatarKey`, `PhotoAddress`, `IsGroup`, `IsDirectoryEntry`, telefonlar, `Organization`, `HasContactDetails`) | `ContactItem` (`core/contacts/item.rs`) | `core/contacts/item.rs`: `the_second_line_says_who_the_person_is`, `a_contact_without_a_name_shows_its_address_or_unnamed` |
| `ContactText.Organization`, `Preview`, `PhoneUri` | `organization()`, `preview()`, `phone_uri()` (`core/contacts/text.rs`) | `core/contacts/text.rs`: `the_organization_joins_what_is_known`, `the_preview_takes_initials_from_the_name_and_color_from_the_address`, `a_phone_link_keeps_the_digits_and_a_leading_plus` |
| `ContactDialog.xaml.cs` (ad bölme, Kaydet denetimi) | `ContactForm` (`core/contacts/form.rs`), `split_name()` | `core/contacts/form.rs`: `a_contact_with_only_a_display_name_is_split_at_the_first_space`, `save_waits_for_a_first_or_last_name`, `a_mistyped_address_is_refused`, `an_empty_address_is_allowed`, `the_title_says_new_or_edit` |

### `DarkMessageColors.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `DarkMessageColors` | `message_html::dark::apply()` (`core/message_html/dark.rs`) | `core/message_html/dark.rs`: `white_backgrounds_become_the_page`, `dark_text_turns_light_and_keeps_its_hue`, `messages_with_their_own_dark_variant_are_left_alone` |
| `DarkMessageColors.Apply()` | `apply()` (`core/message_html/dark.rs`) | `core/message_html/dark.rs`: `white_backgrounds_become_the_page`, `dark_text_turns_light_and_keeps_its_hue`, `colors_that_suit_a_dark_page_are_kept`; `core/message_html.rs`: `the_reading_font_and_zoom_apply` |

### `Diagnostics.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `Diagnostics` | `diagnostics::log(op, kind)` (`core/diagnostics.rs`) | `core/diagnostics.rs`: `a_log_line_has_the_time_and_the_text`, `a_full_log_keeps_one_older_file`, `a_log_that_cannot_be_written_is_skipped` |
| `Diagnostics.LogDirectory` | `paths::Dirs::state_dir` (`core/paths.rs`) | `core/paths.rs`: `xdg_folders_come_first` |
| `Diagnostics.LogPath` | `<state_dir>/postaci.log` (`core/diagnostics.rs`) | `core/diagnostics.rs`: `a_log_line_has_the_time_and_the_text` |
| `Diagnostics.Log()` | `log()` (`core/diagnostics.rs`) | `core/diagnostics.rs`: `a_log_line_has_the_time_and_the_text`, `a_full_log_keeps_one_older_file`, `a_log_that_cannot_be_written_is_skipped` |

### `DirectoryPhotos.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `DirectoryPhotos` | `DirectoryPhotos` (`core/session.rs`) | `core/session.rs`: `a_photo_is_looked_up_once_per_address`, `no_lookup_for_what_is_not_an_address` |
| `DirectoryPhotos.GetAsync()` | `get()` (`core/session.rs`) | `core/session.rs`: `a_photo_is_looked_up_once_per_address`, `no_lookup_for_what_is_not_an_address` |

### `EmojiChoices.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `EmojiChoices.RecentCount`, `Common` | `RECENT_COUNT`, `COMMON` (`core/compose/emoji.rs`) | `core/compose/emoji.rs`: `without_recent_emoji_the_box_shows_the_common_ones_in_order` |
| `EmojiChoices.Ordered()` | `ordered()` | `core/compose/emoji.rs`: `the_last_picked_come_first_without_repeats`, `a_recent_emoji_no_longer_in_the_box_is_left_out` |
| `EmojiChoices.Picked()` | `picked()`; kaydı `app/compose/editor.rs` `EmojiBox` | `core/compose/emoji.rs`: `picking_moves_the_emoji_to_the_front_and_keeps_at_most_eight`, `recent_emoji_are_kept_with_the_preferences` |
| ifade kutusunun "Tümü: Windows + ." satırı (`HtmlEditor`) | Linux'ta yok: masaüstü çapında bir ifade paneli kısayolu yok, satır çizilmez | — |

### `FileKind.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `FileKind` | `FileKind` (`core/format/file_kind.rs`) | `core/format/file_kind.rs`: `file_tags_take_the_office_colors` |
| `FileKinds` | `format::file_kind` modülü: `kind_of(name, is_item)`, `css_class` (`core/format/file_kind.rs`) | `core/format/file_kind.rs`: `file_tags_take_the_office_colors` |
| `FileKinds.Tag()` | `tag()` (`core/format/file_kind.rs`) | `core/format/file_kind.rs`: `files_get_a_colored_tag_only_for_office_and_pdf`, `file_tags_take_the_office_colors` |
| `FileKinds.Glyph()` | XAML'e özgü (Segoe simgesi; uygulama `FileIcon` ile seçer, `app/mail/attachments.rs`) — Görev 2 kararı | — (görsel; `--demo` önizlemesinde denetlendi) |

### `ItemViewModels.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `FolderViewModel` | `FolderViewModel` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders`, `folder_rows_have_names`, `sent_items_and_the_outbox_show_no_unread_count` |
| `FolderViewModel.Id` | `id` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders`, `a_folder_is_emptied_into_deleted_items_or_for_good`; `core/mail/items.rs`: `a_conversation_in_the_reading_pane_is_titled_by_its_topic`; `core/mail/attachments.rs`: `attachment_file_names_stay_inside_the_folder_and_do_not_collide` |
| `FolderViewModel.DisplayName` | `display_name()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `standard_folders_use_the_interface_language` |
| `FolderViewModel.Depth` | `depth` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders` |
| `FolderViewModel.WellKnown` | `well_known` (`core/mail/folders.rs`) | `core/mail/main.rs`: `a_late_answer_for_the_previous_folder_does_not_replace_the_list`, `more_messages_load_under_the_first_page`, `an_empty_folder_says_nothing_under_the_list`; `core/mail/connection.rs`: `load_more_keeps_the_selected_message`, `reconnect_loads_the_folders_that_never_loaded`, `a_new_conversation_comes_in_on_top_and_the_selection_stays`; `core/mail/search.rs`: `a_search_in_all_folders_skips_deleted_items_junk_and_the_outbox_with_their_subfolders` |
| `FolderViewModel.ShowsRecipients` | `shows_recipients()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `standard_folders_use_the_interface_language` |
| `FolderViewModel.UnreadCount` | `unread_count` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `a_closed_folder_shows_its_subfolders_unread_mail`, `sent_items_and_the_outbox_show_no_unread_count`; `core/mail/items.rs`: `marking_a_conversation_unread_counts_all_its_items` |
| `FolderViewModel.TotalCount` | `total_count` (`core/mail/folders.rs`) | `core/mail/actions.rs`: `emptying_deleted_items_clears_it_and_ends_undo`; `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `FolderViewModel.Parent` | `FolderViewModel::parent_id` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders`, `children_of_a_collapsed_folder_are_not_listed` |
| `FolderViewModel.HasChildren` | `has_children` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders` |
| `FolderViewModel.IsExpanded` | `is_expanded` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders`, `a_closed_folder_shows_its_subfolders_unread_mail`; `core/mail/items.rs`: `updating_a_conversation_keeps_it_open` |
| `FolderViewModel.HasUnread` | `has_unread()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `sent_items_and_the_outbox_show_no_unread_count` |
| `FolderViewModel.UnreadText` | `unread_text()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `a_closed_folder_shows_its_subfolders_unread_mail`, `sent_items_and_the_outbox_show_no_unread_count` |
| `FolderViewModel.ChevronGlyph` | XAML'e özgü (Segoe simgesi; `app/mail/folders.rs` `is_expanded`'dan seçer) — Görev 5 kararı | — (görsel; `--demo` önizlemesinde denetlendi) |
| `FolderViewModel.ToggleLabel` | `toggle_label()` (`core/mail/folders.rs`) | doğrudan test yok — `folder_rows_have_names` ile aynı metin tablosundan; düğme `app/mail/folders.rs` |
| `FolderViewModel.AccessibleName` | `accessible_name()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `a_closed_folder_shows_its_subfolders_unread_mail`, `folder_rows_have_names`; `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `read_message_without_flags_reads_only_what_the_row_shows`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `FolderViewModel.ToString()` | XAML'e özgü (WinUI erişilebilirlik adı; Rust'ta `Debug`) | — (ayrı test gerekmez) |
| `FolderViewModel.IsInside()` | `is_inside()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders` |
| `FolderViewModel.Glyph` | XAML'e özgü (Segoe simgesi; `app/mail/folders.rs` `well_known`'dan seçer) — Görev 5 kararı | — (görsel; `--demo` önizlemesinde denetlendi) |
| `FolderViewModel.Flatten()` | `flatten_tree()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders`, `children_of_a_collapsed_folder_are_not_listed` |
| `MessageItemViewModel` | `MessageItemViewModel::for_message`, `for_conversation` (`core/mail/items.rs`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `a_conversation_row_takes_its_newest_senders_initials`, `a_row_in_sent_items_names_the_recipients` |
| `MessageItemViewModel.Summary` | `summary()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients`, `a_row_in_sent_items_names_the_recipients`, `a_conversation_row_takes_its_newest_senders_initials` |
| `MessageItemViewModel.Id` | `id` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `each_folder_is_followed_by_its_subfolders`, `a_folder_is_emptied_into_deleted_items_or_for_good`; `core/mail/items.rs`: `a_conversation_in_the_reading_pane_is_titled_by_its_topic`; `core/mail/attachments.rs`: `attachment_file_names_stay_inside_the_folder_and_do_not_collide` |
| `MessageItemViewModel.Conversation` | `conversation()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients`, `a_conversation_row_takes_its_newest_senders_initials`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.LatestSender` | `latest_sender` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials` |
| `MessageItemViewModel.ItemIds` | `item_ids()` (`core/mail/items.rs`) | `core/mail/items.rs`: `marking_a_conversation_unread_counts_all_its_items` |
| `MessageItemViewModel.ResultFolder` | `MessageItemViewModel::result_folder` (`core/mail/items.rs`) | `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is` |
| `MessageItemViewModel.HasResultFolder` | `has_result_folder()` (`core/mail/items.rs`) | `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is` |
| `MessageItemViewModel.ResultFolderName` | `MessageItemViewModel::result_folder` (`ResultFolder::display_name`) (`core/mail/items.rs`) | `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is` |
| `MessageItemViewModel.ResultFolderGlyph` | XAML'e özgü (Segoe simgesi) — Görev 5 kararı | — (görsel) |
| `MessageItemViewModel.IsRead` | `is_read` (`core/mail/items.rs`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `a_message_opened_under_a_newer_conversation_keeps_its_day`, `marking_a_conversation_unread_counts_all_its_items` |
| `MessageItemViewModel.IsUnread` | `is_unread()` (`core/mail/items.rs`) | `core/mail/items.rs`: `marking_a_conversation_unread_counts_all_its_items`, `message_row_reads_state_sender_subject_and_flags` |
| `MessageItemViewModel.UnreadItems` | `unread_items()` (`core/mail/items.rs`) | `core/mail/items.rs`: `marking_a_conversation_unread_counts_all_its_items` |
| `MessageItemViewModel.SetRead()` | `set_read()` (`core/mail/items.rs`) | `core/mail/items.rs`: `marking_a_conversation_unread_counts_all_its_items` |
| `MessageItemViewModel.MessageCount` | `message_count` (`core/mail/items.rs`) | `core/mail/items.rs`: `updating_a_conversation_keeps_it_open` |
| `MessageItemViewModel.CountText` | `count_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_with_several_messages_opens_in_the_list` |
| `MessageItemViewModel.HasCount` | `has_count()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_with_several_messages_opens_in_the_list` |
| `MessageItemViewModel.CountStyle` | XAML'e özgü (XAML stil adı; uygulama `is_unread`'den sınıf seçer) — Görev 5 kararı | — (görsel) |
| `MessageItemViewModel.CountTextStyle` | XAML'e özgü (XAML stil adı) — Görev 5 kararı | — (görsel) |
| `MessageItemViewModel.HasExpanderColumn` | `has_expander_column()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_with_several_messages_opens_in_the_list` |
| `MessageItemViewModel.CanExpand` | `can_expand()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_with_several_messages_opens_in_the_list` |
| `MessageItemViewModel.Parent` | `parent_id()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_with_several_messages_opens_in_the_list`, `expanding_a_conversation_opens_its_folded_messages` |
| `MessageItemViewModel.IsChild` | `is_child()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.IndentWidth` | `indent_width()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.ShowSubject` | `show_subject()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.HasPreview` | `has_preview()` (`core/mail/items.rs`) | doğrudan test yok — önizleme metninin boş olmamasıdır; satır `app/mail/row.rs` |
| `MessageItemViewModel.UpdateConversation()` | `update_conversation()` (`core/mail/items.rs`) | `core/mail/items.rs`: `updating_a_conversation_keeps_it_open` |
| `MessageItemViewModel.ForThreadMessage()` | `for_thread_message()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.ForPlaceholder()` | `for_placeholder()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.IsPlaceholder` | `is_placeholder` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.Sender` | `sender()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients`, `a_row_in_sent_items_names_the_recipients`, `a_conversation_row_takes_its_newest_senders_initials` |
| `MessageItemViewModel.PhotoAddress` | `photo_address()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients` |
| `MessageItemViewModel.AvatarName` | `avatar_name()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials` |
| `MessageItemViewModel.AvatarKey` | `avatar_key()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials`, `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageItemViewModel.Subject` | `subject()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials`, `message_row_reads_state_sender_subject_and_flags`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.Preview` | `preview()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials`, `a_message_opened_under_a_newer_conversation_keeps_its_day`, `a_conversation_in_the_reading_pane_is_titled_by_its_topic` |
| `MessageItemViewModel.DateText` | `date_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `read_message_without_flags_reads_only_what_the_row_shows`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.HasAttachments` | `has_attachments()` (`core/mail/items.rs`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags` |
| `MessageItemViewModel.IsHighImportance` | `is_high_importance()` (`core/mail/items.rs`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags` |
| `MessageItemViewModel.IsMeeting` | `is_meeting()` (`core/mail/items.rs`) | `core/mail/items.rs`: `meeting_rows_say_what_they_are` |
| `MessageItemViewModel.IsMeetingCancellation` | `is_meeting_cancellation()` (`core/mail/items.rs`) | `core/mail/items.rs`: `meeting_rows_say_what_they_are` |
| `MessageItemViewModel.AccessibleName` | `accessible_name()` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `a_closed_folder_shows_its_subfolders_unread_mail`, `folder_rows_have_names`; `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `read_message_without_flags_reads_only_what_the_row_shows`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageItemViewModel.ToString()` | XAML'e özgü (WinUI erişilebilirlik adı; Rust'ta `accessible_name()`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags` |
| `AttachmentViewModel` | `AttachmentViewModel` (`core/mail/items.rs`) | `core/mail/items.rs`: `several_attachments_are_counted_and_summed`, `pictures_in_the_body_are_not_listed_as_attachments` |
| `AttachmentViewModel.Info` | `info` (`core/mail/items.rs`) | `core/mail/items.rs`: `pictures_in_the_body_are_not_listed_as_attachments`; `core/mail/attachments.rs`: `attachment_file_names_stay_inside_the_folder_and_do_not_collide` |
| `AttachmentViewModel.Name` | `name` (`core/mail/folders.rs`) | `core/mail/folders.rs`: `folder_rows_have_names`; `core/mail/items.rs`: `a_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients`, `a_row_in_sent_items_names_the_recipients`, `pictures_in_the_body_are_not_listed_as_attachments`; `core/mail/attachments.rs`: `attachment_file_names_stay_inside_the_folder_and_do_not_collide` |
| `AttachmentViewModel.SizeText` | `size_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `several_attachments_are_counted_and_summed` |
| `AttachmentViewModel.ToString()` | XAML'e özgü (WinUI erişilebilirlik adı; Rust'ta `AttachmentViewModel::accessible_name()`) | `core/mail/items.rs`: `several_attachments_are_counted_and_summed` |
| `AttachmentViewModel.Kind` | `kind()` (`core/mail/items.rs`) | `core/format/file_kind.rs`: `files_get_a_colored_tag_only_for_office_and_pdf`; `core/mail/watcher.rs`: `changes_arrive_and_a_reconnect_reports_an_empty_batch`; `core/mail/connection.rs`: `only_mail_changes_call_for_a_check` |
| `MessageDetailViewModel` | `MessageDetailViewModel` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date`, `a_conversation_in_the_reading_pane_is_titled_by_its_topic`, `remote_pictures_wait_for_the_reader` |
| `MessageDetailViewModel.allowRemoteContent` | `allow_remote_content` (`core/mail/items.rs`) | `core/mail/items.rs`: `remote_pictures_wait_for_the_reader` |
| `MessageDetailViewModel.ThreadCount` | `thread_count()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_in_the_reading_pane_is_titled_by_its_topic` |
| `MessageDetailViewModel.IsThread` | `is_thread()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date`, `a_conversation_in_the_reading_pane_is_titled_by_its_topic` |
| `MessageDetailViewModel.ThreadText` | `thread_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_in_the_reading_pane_is_titled_by_its_topic` |
| `MessageDetailViewModel.CanExpandThread` | `can_expand_thread()` (`core/mail/items.rs`) | `core/mail/items.rs`: `expanding_a_conversation_opens_its_folded_messages` |
| `MessageDetailViewModel.ExpandThread` | `expand_thread()` (`core/mail/items.rs`) | `core/mail/items.rs`: `expanding_a_conversation_opens_its_folded_messages` |
| `MessageDetailViewModel.HasSeveralAttachments` | `has_several_attachments()` (`core/mail/items.rs`) | `core/mail/items.rs`: `several_attachments_are_counted_and_summed` |
| `MessageDetailViewModel.Detail` | `detail()` (`core/mail/items.rs`) | `core/mail/items.rs`: `several_attachments_are_counted_and_summed`, `pictures_in_the_body_are_not_listed_as_attachments`, `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageDetailViewModel.Subject` | `subject()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials`, `message_row_reads_state_sender_subject_and_flags`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageDetailViewModel.HeaderSubject` | `header_subject()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date`, `a_conversation_in_the_reading_pane_is_titled_by_its_topic` |
| `MessageDetailViewModel.FromName` | `from_name()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageDetailViewModel.FromAddress` | `from_address()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageDetailViewModel.AvatarKey` | `avatar_key()` (`core/mail/items.rs`) | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials`, `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageDetailViewModel.ToText` | `to_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageDetailViewModel.CcText` | `cc_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date` (`has_cc`) |
| `MessageDetailViewModel.HasCc` | `has_cc()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageDetailViewModel.DateText` | `date_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `read_message_without_flags_reads_only_what_the_row_shows`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MessageDetailViewModel.HeaderDateText` | `header_date_text()` (`core/mail/items.rs`) | `core/mail/items.rs`: `the_reading_pane_header_names_the_people_and_the_date` |
| `MessageDetailViewModel.IsHighImportance` | `is_high_importance()` (`core/mail/items.rs`) | doğrudan test yok — iletinin `importance` alanını okur; başlık `app/mail/header.rs` |
| `MessageDetailViewModel.Attachments` | `attachments` (`core/mail/items.rs`) | `core/mail/items.rs`: `several_attachments_are_counted_and_summed`, `pictures_in_the_body_are_not_listed_as_attachments` |
| `MessageDetailViewModel.HasAttachments` | `has_attachments()` (`core/mail/items.rs`) | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags` |
| `MessageDetailViewModel.AllowRemoteContent` | `allow_remote_content` (`core/mail/items.rs`) | `core/mail/items.rs`: `remote_pictures_wait_for_the_reader` |
| `MessageDetailViewModel.HasBlockedContent` | `has_blocked_content()` (`core/mail/items.rs`) | `core/mail/items.rs`: `remote_pictures_wait_for_the_reader` |
| `MessageDetailViewModel.ShowRemoteContentBanner` | `show_remote_content_banner()` (`core/mail/items.rs`) | `core/mail/items.rs`: `remote_pictures_wait_for_the_reader` |
| `MessageDetailViewModel.DisplayHtml` | `body_html()` + `message_html::prepare` (`core/mail/items.rs`, `core/message_html.rs`); çerçeve `app/mail/body.rs` | `core/message_html.rs`: `cid_images_are_served_from_the_app_protocol`, `the_reading_font_and_zoom_apply`; `app/mail/body.rs`: `the_frame_lets_no_script_run` |
| `MessageDetailViewModel.LoadInlineImagesAsync()` | yok: cid resimleri `postaci://cid/…` ile uygulama protokolünden gelir (`app/mail/protocol.rs`) — Görev 10 kararı | `app/mail/protocol.rs`: `protocol_parses_cid_and_attachment_urls`, `protocol_finds_the_attachment_the_url_names` |
| `MessageDetailViewModel.InlineImages` | yok: `postaci://cid/…` (`app/mail/protocol.rs`) — Görev 10 kararı | `app/mail/protocol.rs`: `protocol_finds_the_attachment_the_url_names` |
| `MessageDetailViewModel.ApplyInlineImages()` | yok: `message_html::prepare` cid'i protokol adresine çevirir — Görev 10 kararı | `core/message_html.rs`: `cid_images_are_served_from_the_app_protocol` |

### `LoginViewModel.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `LoginViewModel` | `LoginViewModel` (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in`, `the_steps_show_while_connecting`, `cancel_stops_connecting_and_unlocks_the_fields` |
| `LoginViewModel.UserName` | `user_name` (`core/login.rs`) | `core/login.rs`: `an_empty_user_name_shows_the_address_it_stands_for` |
| `LoginViewModel.EwsUrl` | `ews_url` (`core/login.rs`) | `core/login.rs`: `the_server_address_is_open_only_when_one_was_saved`, `connect_finds_the_server_with_autodiscover_then_signs_in`, `saved_settings_with_a_remembered_password_connect_on_their_own` |
| `LoginViewModel.ShowServerField` | `show_server_field` (`core/login.rs`) | `core/login.rs`: `the_server_address_is_open_only_when_one_was_saved`, `a_server_not_found_opens_its_address_with_the_error` |
| `LoginViewModel.UseWindowsAuth` | yok: Kerberos/Windows oturumu taşınmadı — Görev 4 kararı | — (bu aşamada yok) |
| `LoginViewModel.RememberPassword` | `remember_password` (`core/login.rs`) | `core/login.rs`: `an_unavailable_keyring_disables_remember_with_its_reason` |
| `LoginViewModel.ErrorMessage` | `error_message` (`core/login.rs`) | `core/login.rs`: `a_refused_password_is_shown_under_the_password_field_and_not_retried`, `a_missing_password_is_shown_under_the_password_field`, `a_server_not_found_opens_its_address_with_the_error` |
| `LoginViewModel.PasswordError` | `password_error` (`core/login.rs`) | `core/login.rs`: `a_refused_password_is_shown_under_the_password_field_and_not_retried`, `a_password_refused_by_the_mailbox_is_shown_under_the_password_field`, `a_missing_password_is_shown_under_the_password_field` |
| `LoginViewModel.ServerError` | `server_error` (`core/login.rs`) | `core/login.rs`: `a_server_not_found_opens_its_address_with_the_error` |
| `LoginViewModel.IsFindingServer` | `is_finding_server` (`core/login.rs`) | `core/login.rs`: `the_steps_show_while_connecting`, `cancel_stops_connecting_and_unlocks_the_fields` |
| `LoginViewModel.ServerFound` | `LoginState::server_found` (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in`, `the_steps_show_while_connecting` |
| `LoginViewModel.ConnectingText` | `connecting_text` (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in`, `the_steps_show_while_connecting` |
| `LoginViewModel.IsPasswordLogin` | yok: tek yöntem parola — Görev 4 kararı | — (bu aşamada yok) |
| `LoginViewModel.IsIdle` | `LoginState::is_idle()` (`core/login.rs`) | `core/login.rs`: `cancel_stops_connecting_and_unlocks_the_fields` |
| `LoginViewModel.IsConnecting` | `LoginState::is_busy` (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in` |
| `LoginViewModel.HasErrorMessage` | `LoginState::has_error()` (`core/login.rs`) | `core/login.rs`: `a_missing_password_is_shown_under_the_password_field` |
| `LoginViewModel.HasPasswordError` | `LoginState::password_error` (Some/None) (`core/login.rs`) | `core/login.rs`: `a_missing_password_is_shown_under_the_password_field`, `a_refused_password_is_shown_under_the_password_field_and_not_retried` |
| `LoginViewModel.HasServerError` | `LoginState::server_error` (Some/None) (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in` |
| `LoginViewModel.UserNamePlaceholder` | `user_name_placeholder()` (`core/login.rs`) | `core/login.rs`: `an_empty_user_name_shows_the_address_it_stands_for` |
| `LoginViewModel.ShowServerStep` | `show_server_step()` (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in`, `the_steps_show_while_connecting`, `cancel_stops_connecting_and_unlocks_the_fields` |
| `LoginViewModel.ServerStepText` | `server_step_text()` (`core/login.rs`) | `core/login.rs`: `the_steps_show_while_connecting` |
| `LoginViewModel.HasError` | `has_error()` (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in`, `cancel_stops_connecting_and_unlocks_the_fields` |
| `LoginViewModel.CanAutoConnect` | `can_auto_connect()` (`core/login.rs`) | `core/login.rs`: `saved_settings_with_a_remembered_password_connect_on_their_own`, `after_the_server_refused_the_password_it_is_asked_for_not_tried_again` |
| `LoginViewModel.IsConnected` | `is_connected` (`core/login.rs`) | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in`, `cancel_stops_connecting_and_unlocks_the_fields`, `a_refused_password_is_shown_under_the_password_field_and_not_retried` |
| `LoginViewModel.Connected` | `Connected` (`core/login.rs`) | `core/mail/connection.rs`: `a_refused_password_while_connected_stops_everything_and_asks_again` |
| `LoginViewModel.ShowServer` | `show_server()` (`core/login.rs`) | `core/login.rs`: `the_server_address_is_open_only_when_one_was_saved` |
| `LoginViewModel.ConnectAsync` | `connect()` (`core/login.rs`) | `core/login.rs`: `connect_needs_an_address`, `connect_finds_the_server_with_autodiscover_then_signs_in`, `the_steps_show_while_connecting` |

### `MailFormat.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MailFormat` | `format::mail_format` modülü (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `list_time_shows_only_the_hour_today_and_yesterday`, `day_and_month_follow_the_culture_order` |
| `MailFormat.now` | `now()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `a_row_names_its_day_only_where_the_heading_does_not`, `a_message_opened_under_a_newer_conversation_keeps_its_day`, `list_time_shows_only_the_hour_today_and_yesterday`; `core/message_html.rs`: `the_newest_and_unread_messages_are_open_the_older_folded`, `a_header_has_the_short_date_with_the_full_one_on_hover_and_the_recipients_joined`, `conversation_headers_have_no_fixed_text_colors`; `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags`, `read_message_without_flags_reads_only_what_the_row_shows`, `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `MailFormat.DayGroup()` | `groups::group_key`, `group_title` (`core/format/groups.rs`) | `core/format/groups.rs`: `a_message_goes_under_its_day`, `earlier_in_the_month_than_last_week_has_its_own_heading`, `a_us_week_starts_on_sunday` |
| `MailFormat.LongDate()` | `long_date()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `the_long_date_names_the_weekday_and_time`; `core/message_html.rs`: `a_header_has_the_short_date_with_the_full_one_on_hover_and_the_recipients_joined` |
| `MailFormat.DayMonth()` | `day_month()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `day_and_month_follow_the_culture_order` |
| `MailFormat.DayMonthYear()` | `day_month_year()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `day_and_month_follow_the_culture_order` |
| `MailFormat.DayRange()` | `day_range()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `a_span_of_days_names_a_shared_month_and_year_once` |
| `MailFormat.FileSize()` | `file_size()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `file_sizes_use_the_cultures_decimal_separator` |
| `MailFormat.PlainTextToHtml()` | `message_html::text_body()` (`core/message_html.rs`); yazmada `compose::html::plain_text_to_html()` (`core/compose/html.rs`) | `core/message_html.rs`: `a_plain_text_body_is_shown_as_written`; `core/compose/html.rs`: `a_legacy_plain_signature_becomes_html` |
| `MailFormat.PrepareForDisplay()` | `message_html::prepare()` (`core/message_html.rs`) | `core/message_html.rs`: `a_hostile_body_runs_nothing_and_loads_nothing_remote`, `remote_pictures_load_once_allowed`, `dark_scheme_is_offered_only_when_asked` |
| `MailFormat.HasRemoteContent()` | `has_remote_content()` (`core/message_html.rs`) | `core/message_html.rs`: `a_hostile_body_runs_nothing_and_loads_nothing_remote`, `remote_content_is_what_the_banner_offers` |
| `MailFormat.DarkPageBackground` | `BodyOptions::dark_background` (`core/message_html.rs`) | `core/message_html.rs`: `only_the_dark_scheme_adapts_colors` |
| `PageColorScheme` | `BodyOptions { dark, light_background }` (`core/message_html.rs`); seçim `app/mail/body.rs` `body_options` | `core/message_html.rs`: `dark_scheme_is_offered_only_when_asked`, `only_the_dark_scheme_adapts_colors`; `app/mail/body.rs`: `bodies_are_dark_only_in_the_dark_app_with_dark_bodies_on` |
| `PageColorScheme.IsOpenInThread()` | `is_open_in_thread()` (`core/message_html.rs`) | `core/message_html.rs`: `the_newest_and_unread_messages_are_open_the_older_folded` |
| `PageColorScheme.RecipientLine()` | `recipient_line()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `a_recipient_line_names_up_to_four_then_counts_the_rest` |
| `PageColorScheme.PrintHeader()` | `print_header()` (`core/message_html.rs`) | `core/message_html.rs`: `a_printout_starts_with_the_header` |
| `PageColorScheme.AddPrintHeader()` | `add_print_header()` (`core/message_html.rs`) | `core/message_html.rs`: `a_printout_starts_with_the_header` |
| `PageColorScheme.ConversationTopic()` | `conversation_topic()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `a_conversation_title_leaves_out_reply_prefixes` |
| `PageColorScheme.ShownRecipients()` | `shown_recipients()` (`core/format/mail_format.rs`) | `core/format/mail_format.rs`: `a_recipient_line_names_up_to_four_then_counts_the_rest` |
| `PageColorScheme.DefaultComposeFont` | `DEFAULT_COMPOSE_FONT` (`core/compose/html.rs`) | `core/compose/html.rs`: `font_names_cannot_break_out_of_css` |
| `PageColorScheme.DefaultComposeFontSize` | `UserPreferences::compose_font_size` varsayılanı 11 (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults`; `app/compose/editor.rs`: `the_compose_font_reaches_the_body` |
| `PageColorScheme.FontStack()` | `font_stack()` (`core/compose/html.rs`) | `core/compose/html.rs`: `font_names_cannot_break_out_of_css` |
| `PageColorScheme.WrapComposedHtml()` | `wrap_composed_html()` (`core/compose/html.rs`) | `core/compose/html.rs`: `font_names_cannot_break_out_of_css`; `core/compose/view_model.rs`: `sending_restores_cid_images_and_the_original_styles` |
| `PageColorScheme.fontFamily` | `font_family` (`core/message_html.rs`) | `core/message_html.rs`: `the_reading_font_and_zoom_apply` |
| `PageColorScheme.ApplyReadingPreferences()` | `prepare()`'in `BodyOptions` `font_family`, `override_fonts`, `zoom` alanları (`core/message_html.rs`) | `core/message_html.rs`: `the_reading_font_and_zoom_apply` |
| `PageColorScheme.ExtractHead()` | `prepare()` içinde (gövdenin `<head>`'i korunur, CSP eklenir) (`core/message_html.rs`) | `core/message_html.rs`: `a_hostile_body_runs_nothing_and_loads_nothing_remote`, `extract_body_html_drops_document_wrapper_and_scripts` |
| `PageColorScheme.ExtractBodyHtml()` | `extract_body_html()` (`core/message_html.rs`) | `core/message_html.rs`: `extract_body_html_drops_document_wrapper_and_scripts` |
| `PageColorScheme.HtmlToPlainText()` | `html_to_plain_text()` (`core/message_html.rs`) | `core/message_html.rs`: `html_to_plain_text_keeps_line_structure` |
| `PageColorScheme.ReplaceContentId()` | `prepare()` cid'i `postaci://cid/…` yapar (`core/message_html.rs`) — Görev 10 kararı | `core/message_html.rs`: `cid_images_are_served_from_the_app_protocol`, `a_body_references_a_picture_by_its_content_id` |
| `PageColorScheme.ReferencesContentId()` | `references_content_id()` (`core/message_html.rs`) | `core/message_html.rs`: `a_body_references_a_picture_by_its_content_id` |
| `PageColorScheme.ExtractInlineImages()` | `extract_inline_images()` (`core/compose/html.rs`) | `core/compose/html.rs`: `pasted_pictures_become_inline_attachments`, `invalid_base64_stays_as_it_is` |
| `PageColorScheme.GuessContentType()` | `guess_content_type()` (`core/compose/html.rs`) | `core/compose/html.rs`: `content_types_by_extension` |
| (yazma) `ExtractHead()`, `ReplaceContentId()` yazma tarafı | `extract_head()`, `replace_content_id()` (`core/compose/html.rs`): düzenleyiciye giden başlıkta betik kalmaz, gönderirken `data:` resimler yeniden `cid:` olur | `core/compose/html.rs`: `extract_head_keeps_styles_and_drops_scripts`, `editor_html_never_carries_scripts`, `content_ids_are_replaced_whatever_their_brackets_and_case` |
| `RecipientParser` | `format::recipients` modülü: `parse`, `parse_named`, `last_token`, `replace_last_token` (`core/format/recipients.rs`); yazmada önerilerin aranan adı `last_token` (`ComposeViewModel::suggest_recipients`) | `core/format/recipients.rs`: `names_quotes_and_invalid_tokens`, `replaces_the_token_being_typed` |
| `RecipientParser.Parse()` | `parse()` (`core/format/recipients.rs`) | `core/format/recipients.rs`: `names_quotes_and_invalid_tokens`, `the_same_address_in_other_case_counts_once` |
| `RecipientParser.ParseNamed()` | `parse_named()` (`core/format/recipients.rs`) | `core/format/recipients.rs`: `named_addresses_keep_the_typed_names` |
| `RecipientParser.LastToken()` | `last_token()` (`core/format/recipients.rs`) | `core/format/recipients.rs`: `replaces_the_token_being_typed` |
| `RecipientParser.ReplaceLastToken()` | `replace_last_token()` (`core/format/recipients.rs`) | `core/format/recipients.rs`: `replaces_the_token_being_typed` |

### `MailTipsText.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MailTipsText.MaxLines`, `LargeAudience` | `MAX_LINES`, `LARGE_AUDIENCE` (`core/compose/mail_tips.rs`) | `core/compose/mail_tips.rs`: `problems_come_first_and_the_list_is_capped`, `small_lists_and_quiet_recipients_say_nothing` |
| `MailTipsText.Lines()` | `lines()` | `core/compose/mail_tips.rs`: `says_what_matters_with_names`, `size_limit_only_when_exceeded`, `long_automatic_replies_are_shortened` |

### `MailboxWatcher.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MailboxWatcher` | `MailboxWatcher::start` (`core/mail/watcher.rs`) | `core/mail/watcher.rs`: `changes_arrive_and_a_reconnect_reports_an_empty_batch`, `a_refused_password_stops_the_watcher` |
| `MailboxWatcher.ConnectionMinutes` | akış bağlantısının süresi, `watcher.rs` sabiti | `core/mail/watcher.rs`: `changes_arrive_and_a_reconnect_reports_an_empty_batch` |
| `MailboxWatcher.FirstRetryDelay` | 15 sn ilk bekleme (`core/mail/watcher.rs`) | `core/mail/watcher.rs`: `the_watcher_backs_off_from_15_seconds_to_5_minutes` |
| `MailboxWatcher.MaxRetryDelay` | 5 dk en uzun bekleme (`core/mail/watcher.rs`) | `core/mail/watcher.rs`: `the_watcher_backs_off_from_15_seconds_to_5_minutes` |
| `MailboxWatcher.Changed` | `MailboxWatcher::start(client, on_events)` geri çağrısı (`core/mail/watcher.rs`) | `core/mail/watcher.rs`: `changes_arrive_and_a_reconnect_reports_an_empty_batch` |
| `MailboxWatcher.IsConnected` | `is_connected()` (`core/mail/watcher.rs`) | `core/mail/watcher.rs`: `the_watcher_backs_off_from_15_seconds_to_5_minutes` |
| `MailboxWatcher.Wake()` | `wake()` (`core/mail/watcher.rs`) | `core/mail/watcher.rs`: `waking_connects_again_at_once` |
| `MailboxWatcher.RunAsync()` | `MailboxWatcher::start` içindeki görev (`core/mail/watcher.rs`) | `core/mail/watcher.rs`: `changes_arrive_and_a_reconnect_reports_an_empty_batch`, `waking_connects_again_at_once` |

### `MainViewModel.Connection.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MainViewModel` | `MainViewModel` (`core/mail/connection.rs`) | `core/mail/connection.rs`: `new_mail_arriving_keeps_the_selected_message`, `mail_read_or_gone_elsewhere_follows_in_the_list` |
| `MainViewModel.IsOffline` | `MailState::is_offline` (`core/mail/list.rs`) | `core/mail/connection.rs`: `the_offline_strip_clears_when_the_server_answers_again` |
| `MainViewModel.OfflineDetail` | `MailState::offline_detail()` (`core/mail/list.rs`) | `core/mail/connection.rs`: `the_offline_strip_clears_when_the_server_answers_again` |
| `MainViewModel.HasOfflineDetail` | `!offline_detail().is_empty()` (`core/mail/list.rs`) | `core/mail/connection.rs`: `the_offline_strip_clears_when_the_server_answers_again` |
| `MainViewModel.SetReachable()` | `set_reachable()` (`core/mail/connection.rs`); ağ izleyicisi `app/shell.rs` | `core/mail/connection.rs`: `the_offline_strip_clears_when_the_server_answers_again`, `reconnect_loads_the_folders_that_never_loaded` |
| `MainViewModel.ReconnectAsync` | `reconnect()` (`core/mail/connection.rs`) | `core/mail/connection.rs`: `the_offline_strip_clears_when_the_server_answers_again`, `reconnect_loads_the_folders_that_never_loaded`, `only_mail_changes_call_for_a_check` |

### `MainViewModel.Folders.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MainViewModel` | `MainViewModel` (`core/mail/main.rs`, `core/mail/actions.rs`) | `core/mail/main.rs`: `subfolders_hide_and_show_and_the_choice_is_kept` |
| `MainViewModel.CanEmpty()` | `emptying()` (`core/mail/folders.rs`; Linux'ta öteki klasörler de, `docs/kararlar.md`) | `core/mail/actions.rs`: `emptying_deleted_items_clears_it_and_ends_undo`; `core/mail/folders.rs`: `a_folder_is_emptied_into_deleted_items_or_for_good` |
| `MainViewModel.MarkFolderReadAsync()` | `mark_folder_read()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `marking_a_folder_read_marks_its_rows_and_count`, `an_action_that_fails_without_a_connection_still_says_so` |
| `MainViewModel.EmptyFolderAsync()` | `empty_folder()` (`core/mail/actions.rs`) | `core/mail/main.rs`: `an_empty_folder_says_nothing_under_the_list`; `core/mail/actions.rs`: `emptying_deleted_items_clears_it_and_ends_undo`; `core/mail/list.rs`: `an_empty_folder_shows_its_own_words`, `an_empty_folder_leaves_the_reading_pane_blank` |
| `MainViewModel.HasPlaceholderDetail` | `has_placeholder_detail()` (`core/mail/list.rs`) | `core/mail/list.rs`: `the_empty_reading_pane_says_what_waits_in_the_folder` |
| `MainViewModel.CanOpenFirstUnread` | `can_open_first_unread()` (`core/mail/list.rs`) | `core/mail/main.rs`: `open_first_unread_opens_the_first_unread_row`; `core/mail/list.rs`: `the_empty_reading_pane_says_what_waits_in_the_folder` |
| `MainViewModel.OpenFirstUnread` | `open_first_unread()` (`core/mail/main.rs`) | `core/mail/main.rs`: `open_first_unread_opens_the_first_unread_row` |
| `MainViewModel.VisibleFolders` | `MailState::visible_folders()` (`core/mail/list.rs`) | `core/mail/main.rs`: `subfolders_hide_and_show_and_the_choice_is_kept`, `closing_the_folder_around_the_open_one_opens_it_and_opening_a_hidden_one_shows_it` |
| `MainViewModel.SetFolderExpanded()` | `set_folder_expanded()` (`core/mail/main.rs`) | `core/mail/main.rs`: `subfolders_hide_and_show_and_the_choice_is_kept`, `closing_the_folder_around_the_open_one_opens_it_and_opening_a_hidden_one_shows_it` |

### `MainViewModel.Move.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MainViewModel` | `MainViewModel` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone`, `a_delete_can_be_undone` |
| `MainViewModel.Undo` | `undo()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone`, `a_delete_can_be_undone`, `deleting_in_deleted_items_asks_before_hard_delete` |
| `MainViewModel.DeleteAsync` | `delete()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `a_delete_can_be_undone`, `deleting_in_deleted_items_asks_before_hard_delete`, `emptying_deleted_items_clears_it_and_ends_undo` |
| `MainViewModel.MoveToAsync` | `move_to()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone`, `undo_after_switching_folder_still_restores`, `the_undo_offer_closes_by_itself` |
| `MainViewModel.MoveAsync()` | `move_to()`, `drop_on_folder()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone`, `rows_dropped_on_a_folder_move_there`, `a_failed_move_keeps_the_rows_and_says_so` |

### `MainViewModel.Search.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MainViewModel` | `MainViewModel` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_newer_search_replaces_an_older_slower_one`, `another_folder_ends_the_search` |
| `MainViewModel.Filters` | `filters()` (`core/mail/search.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for`, `quick_filters_narrow_the_list_and_the_title_says_so`; `core/mail/list.rs`: `a_filter_that_leaves_nothing_says_so_and_can_be_taken_off`; `core/mail/main.rs`: `filters_and_the_conversation_view_reload_the_list` |
| `MainViewModel.FilterUnread` | `MailFilters::with(MailFilter::Unread, on)` (`core/mail/list.rs`) | `core/mail/search.rs`: `quick_filters_narrow_the_list_and_the_title_says_so` |
| `MainViewModel.FilterAttachments` | `MailFilter::Attachments` (`core/mail/list.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for`, `quick_filters_narrow_the_list_and_the_title_says_so` |
| `MainViewModel.FilterImportant` | `MailFilter::Important` (`core/mail/list.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for` |
| `MainViewModel.IsSearchActive` | `is_search_active()` (`core/mail/list.rs`) | `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is`, `status_line_is_hidden_while_searching`, `another_folder_ends_the_search`; `core/mail/list.rs`: `a_filter_that_leaves_nothing_says_so_and_can_be_taken_off`; `core/mail/main.rs`: `filters_and_the_conversation_view_reload_the_list` |
| `MainViewModel.ShowConversationToggle` | `show_conversation_toggle()` (`core/mail/list.rs`) | `core/mail/search.rs`: `quick_filters_narrow_the_list_and_the_title_says_so` |
| `MainViewModel.SearchAllFolders` | `search_all_folders` (`core/mail/list.rs`) | `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is` |
| `MainViewModel.ListTitle` | `list_title()` (`core/mail/list.rs`) | `core/mail/search.rs`: `quick_filters_narrow_the_list_and_the_title_says_so`, `a_search_in_all_folders_shows_where_each_result_is`, `a_newer_search_replaces_an_older_slower_one` |
| `MainViewModel.HighlightTerms` | `highlight_terms()` (`core/mail/search.rs`) | `core/mail/search.rs`: `only_plain_words_are_marked`, `a_search_in_all_folders_shows_where_each_result_is`, `another_folder_ends_the_search` |
| `MainViewModel.SearchAsync` | `search()` (`core/mail/main.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for`, `a_search_in_several_folders_is_merged_newest_first`, `a_search_in_all_folders_skips_deleted_items_junk_and_the_outbox_with_their_subfolders`; `core/mail/list.rs`: `an_empty_list_says_whether_a_search_found_nothing` |
| `MainViewModel.ClearSearchAsync` | `clear_search()` (`core/mail/main.rs`) | `core/mail/search.rs`: `status_line_is_hidden_while_searching` |

### `MainViewModel.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MainViewModel` | `MainViewModel` (`core/mail/main.rs`) | `core/mail/main.rs`: `the_inbox_opens_first_with_its_messages`, `more_messages_load_under_the_first_page` |
| `MainViewModel.MessageGroups` | `MailState::groups()` (`core/mail/list.rs`) | `core/mail/list.rs`: `rows_go_under_day_headings_and_messages_under_their_conversation` |
| `MainViewModel.AccountEmail` | `MailState::account_email` (`core/mail/list.rs`) | `core/mail/main.rs`: `the_account_name_is_the_address_when_the_directory_knows_no_one` |
| `MainViewModel.AccountName` | `account_name` (`core/mail/list.rs`) | `core/mail/main.rs`: `the_account_name_is_the_address_when_the_directory_knows_no_one`; `core/mail/list.rs`: `the_inbox_count_and_the_account_title` |
| `MainViewModel.AccountTitle` | `account_title()` (`core/mail/list.rs`) | `core/mail/main.rs`: `the_account_name_is_the_address_when_the_directory_knows_no_one`; `core/mail/list.rs`: `the_inbox_count_and_the_account_title` |
| `MainViewModel.HasAccountName` | `has_account_name()` (`core/mail/list.rs`) | `core/mail/list.rs`: `the_inbox_count_and_the_account_title` |
| `MainViewModel.Client` | `client()` (`core/mail/main.rs`) | `core/session.rs`: `the_session_routes_requests_to_the_mailbox`; `core/mail/watcher.rs`: `the_watcher_backs_off_from_15_seconds_to_5_minutes`, `changes_arrive_and_a_reconnect_reports_an_empty_batch`, `waking_connects_again_at_once` |
| `MainViewModel.Folders` | `folders` (`core/mail/list.rs`) | `core/mail/main.rs`: `subfolders_hide_and_show_and_the_choice_is_kept`; `core/mail/list.rs`: `the_empty_reading_pane_says_what_waits_in_the_folder`; `core/mail/connection.rs`: `reconnect_loads_the_folders_that_never_loaded`; `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first`, `a_search_in_all_folders_skips_deleted_items_junk_and_the_outbox_with_their_subfolders`, `a_search_in_all_folders_shows_where_each_result_is` |
| `MainViewModel.InboxUnreadCount` | `inbox_unread_count()` (`core/mail/list.rs`) | `core/mail/list.rs`: `the_inbox_count_and_the_account_title` |
| `MainViewModel.NewMailArrived` | `MailEvent::NewMailArrived` (`core/mail/main.rs`) | `core/mail/connection.rs`: `new_mail_arriving_keeps_the_selected_message` |
| `MainViewModel.MessagesRead` | `MailEvent::MessagesRead` (`core/mail/main.rs`) | `core/mail/connection.rs`: `mail_read_or_gone_elsewhere_follows_in_the_list` |
| `MainViewModel.Messages` | `messages` (`core/mail/list.rs`) | `core/mail/main.rs`: `the_inbox_opens_first_with_its_messages`, `selecting_marks_read_when_mode_is_when_selected`, `a_read_receipt_request_is_not_answered_silently`; `core/mail/list.rs`: `placeholder_rows_show_only_while_an_empty_list_loads`, `an_empty_folder_leaves_the_reading_pane_blank`, `the_read_button_says_what_it_will_do`; `core/mail/actions.rs`: `toggle_read_marks_the_selection_read_or_all_read_unread`, `mark_read_and_unread_send_only_the_rows_that_change`, `deleting_in_deleted_items_asks_before_hard_delete`; `core/mail/connection.rs`: `load_more_keeps_the_selected_message`, `mail_read_or_gone_elsewhere_follows_in_the_list`, `reconnect_loads_the_folders_that_never_loaded`; `core/mail/search.rs`: `quick_filters_narrow_the_list_and_the_title_says_so`, `a_search_in_all_folders_shows_where_each_result_is`, `another_folder_ends_the_search` |
| `MainViewModel.SelectedItems` | `MailState::selected_items()` (`core/mail/list.rs`) | `core/mail/actions.rs`: `toggle_read_marks_the_selection_read_or_all_read_unread`, `a_delete_can_be_undone` |
| `MainViewModel.HasSelection` | `has_selection()` (`core/mail/list.rs`) | `core/mail/list.rs`: `several_selected_messages_are_counted_in_the_reading_pane` |
| `MainViewModel.IsMultiSelect` | `is_multi_select()` (`core/mail/list.rs`) | `core/mail/list.rs`: `several_selected_messages_are_counted_in_the_reading_pane` |
| `MainViewModel.PlaceholderText` | `placeholder_text()` (`core/mail/list.rs`) | `core/mail/list.rs`: `several_selected_messages_are_counted_in_the_reading_pane` |
| `MainViewModel.SetSelection()` | `set_selection()` (`core/mail/main.rs`) | `core/mail/main.rs`: `selecting_marks_read_when_mode_is_when_selected`, `a_read_receipt_request_is_not_answered_silently`, `never_mode_does_not_mark_read` |
| `MainViewModel.ToggleMarksRead` | `toggle_marks_read()` (`core/mail/list.rs`) | `core/mail/list.rs`: `the_read_button_says_what_it_will_do` |
| `MainViewModel.ToggleReadLabel` | `toggle_read_label()` (`core/mail/list.rs`) | `core/mail/list.rs`: `the_read_button_says_what_it_will_do` |
| `MainViewModel.ToggleReadShortcut` | `toggle_read_shortcut()` (`core/mail/list.rs`) | `core/mail/list.rs`: `the_read_button_says_what_it_will_do` |
| `MainViewModel.ToggleReadToolTip` | `MailState::toggle_read_tooltip()` (`core/mail/list.rs`) | `core/mail/list.rs`: `the_read_button_says_what_it_will_do` |
| `MainViewModel.IsConversationView` | `MailState::is_conversation_view` (`core/mail/list.rs`) | `core/mail/main.rs`: `filters_and_the_conversation_view_reload_the_list`, `conversation_view_lists_threads_and_opens_the_whole_conversation` |
| `MainViewModel.IsMeetingRequest` | `MailState::is_meeting_request` (`core/mail/list.rs`) | `demo/calendar_tests.rs`: `opening_an_invitation_shows_its_meeting_with_the_message` |
| `MainViewModel.IsMeetingCancellation` | `MailState::is_meeting_cancellation` (`core/mail/list.rs`) | `demo/calendar_tests.rs`: `opening_a_cancellation_shows_its_band_and_removing_the_meeting_says_so` |
| `MainViewModel.IsMeetingReply` | `MailState::is_meeting_reply` (`core/mail/list.rs`) | `demo/calendar_tests.rs`: `opening_a_reply_shows_its_band` |
| `MainViewModel.ShowsMeetingBand` | `MailState::shows_meeting_band` (`core/mail/list.rs`); şerit `app/mail/meeting.rs` | `demo/calendar_tests.rs`: `opening_an_invitation_shows_its_meeting_with_the_message`, `opening_a_reply_shows_its_band` |
| `MainViewModel.MeetingBandName` | `MailState::meeting_band_name` (`core/mail/list.rs`) | `demo/calendar_tests.rs`: `opening_a_reply_shows_its_band` |
| `MainViewModel.HasInvitation` | `MailState::invitation` (`Option<MeetingBand>`, `core/mail/list.rs`, `core/calendar/band.rs`) | `demo/calendar_tests.rs`: `opening_an_invitation_shows_its_meeting_with_the_message` |
| `MainViewModel.HasCurrent` | `MailState::has_current()` (`core/mail/list.rs`) | `core/mail/list.rs`: `an_empty_folder_leaves_the_reading_pane_blank` |
| `MainViewModel.ShowPlaceholder` | `show_placeholder()` (`core/mail/list.rs`) | `core/mail/main.rs`: `the_inbox_opens_first_with_its_messages`, `an_empty_folder_says_nothing_under_the_list`; `core/mail/list.rs`: `an_empty_folder_leaves_the_reading_pane_blank` |
| `MainViewModel.HasMore` | `has_more` (`core/mail/list.rs`) | `core/mail/main.rs`: `the_inbox_opens_first_with_its_messages`; `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MainViewModel.IsListEmpty` | `is_list_empty()` (`core/mail/list.rs`) | `core/mail/main.rs`: `an_empty_folder_says_nothing_under_the_list`; `core/mail/list.rs`: `placeholder_rows_show_only_while_an_empty_list_loads` |
| `MainViewModel.ShowListSkeleton` | `show_list_skeleton()` (`core/mail/list.rs`) | `core/mail/list.rs`: `placeholder_rows_show_only_while_an_empty_list_loads` |
| `MainViewModel.EmptyListText` | `empty_list_text()` (`core/mail/list.rs`) | `core/mail/list.rs`: `an_empty_list_says_whether_a_search_found_nothing`, `an_empty_folder_shows_its_own_words`, `a_filter_that_leaves_nothing_says_so_and_can_be_taken_off` |
| `MainViewModel.EmptyListDetail` | `empty_list_detail()` (`core/mail/list.rs`) | `core/mail/main.rs`: `an_empty_folder_says_nothing_under_the_list`; `core/mail/list.rs`: `an_empty_list_says_whether_a_search_found_nothing`, `an_empty_folder_shows_its_own_words`, `a_filter_that_leaves_nothing_says_so_and_can_be_taken_off` |
| `MainViewModel.HasEmptyListDetail` | `has_empty_list_detail()` (`core/mail/list.rs`) | `core/mail/list.rs`: `an_empty_list_says_whether_a_search_found_nothing` |
| `MainViewModel.EmptyListGlyph` | XAML'e özgü (Segoe simgesi; uygulama `empty_kind()`'dan seçer, `app/mail/list.rs`) | `core/mail/list.rs`: `an_empty_folder_shows_its_own_words` |
| `MainViewModel.CanClearFilters` | `can_clear_filters()` (`core/mail/list.rs`) | `core/mail/main.rs`: `filters_and_the_conversation_view_reload_the_list`; `core/mail/list.rs`: `an_empty_folder_shows_its_own_words`, `a_filter_that_leaves_nothing_says_so_and_can_be_taken_off` |
| `MainViewModel.ClearFiltersText` | `clear_filters_text()` (`core/mail/list.rs`) | `core/mail/list.rs`: `a_filter_that_leaves_nothing_says_so_and_can_be_taken_off` |
| `MainViewModel.ClearFiltersAsync` | `clear_filters()` (`core/mail/main.rs`) | `core/mail/main.rs`: `filters_and_the_conversation_view_reload_the_list` |
| `MainViewModel.IsLoadingMessage` | `is_loading_message` (`core/mail/list.rs`) | `core/mail/main.rs`: `a_late_body_for_the_previous_message_is_not_shown`, `a_message_that_cannot_be_read_says_so`, `the_message_below_is_read_ahead_and_opens_without_a_wait` |
| `MainViewModel.SearchText` | `search_text` (`core/mail/list.rs`) | `core/mail/search.rs`: `status_line_is_hidden_while_searching`, `another_folder_ends_the_search` |
| `MainViewModel.ActiveQuery` | `active_query` (`core/mail/list.rs`) | `core/mail/list.rs`: `an_empty_list_says_whether_a_search_found_nothing` |
| `MainViewModel.StatusText` | `status_text` (`core/mail/list.rs`) | `core/mail/main.rs`: `the_inbox_opens_first_with_its_messages`, `an_empty_folder_says_nothing_under_the_list`, `filters_and_the_conversation_view_reload_the_list`; `core/mail/connection.rs`: `new_mail_arriving_keeps_the_selected_message`, `the_page_reports_what_it_did_with_an_attachment`; `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is`, `status_line_is_hidden_while_searching` |
| `MainViewModel.ErrorMessage` | `error_message` (`core/mail/list.rs`) | `core/mail/main.rs`: `selecting_marks_read_when_mode_is_when_selected`, `a_message_that_cannot_be_read_says_so`, `the_list_without_a_connection_says_so_quietly`; `core/mail/actions.rs`: `undo_after_switching_folder_still_restores`, `a_failed_move_keeps_the_rows_and_says_so`, `deleting_a_message_already_gone_elsewhere_just_takes_its_row_out`; `core/mail/connection.rs`: `a_refused_password_while_connected_stops_everything_and_asks_again`, `the_offline_strip_clears_when_the_server_answers_again`, `send_receive_says_what_went_wrong_and_the_next_check_takes_it_away` |
| `MainViewModel.ConfirmAsync` | `confirm` (`core/mail/main.rs`) | `core/mail/actions.rs`: `deleting_in_deleted_items_asks_before_hard_delete` |
| `MainViewModel.ComposeRequested` | `new_mail()`/`reply()`/… yazma modelini döndürür, uygulama `compose::window::open()` ile pencereyi açar; olaylarını `request_compose` izler (`core/mail/main.rs`, `app/mail/mod.rs` `open_compose`) | `core/mail/main.rs`: `replying_starts_from_the_open_message`, `saving_a_draft_refreshes_the_drafts_folder_when_shown`, `a_refused_password_while_sending_signs_out_once` |
| `MainViewModel.OpenWhenLoaded` | `open_when_loaded()` (`core/mail/from_notification.rs`) | `core/mail/from_notification.rs`: `started_from_a_notification_the_message_opens_once_the_inbox_is_loaded` |
| `MainViewModel.InitializeAsync()` | `initialize()` (`core/mail/main.rs`) | `core/mail/main.rs`: `a_late_answer_for_the_previous_folder_does_not_replace_the_list`, `more_messages_load_under_the_first_page`, `an_empty_folder_says_nothing_under_the_list`; `core/mail/connection.rs`: `load_more_keeps_the_selected_message`, `reconnect_loads_the_folders_that_never_loaded`, `a_new_conversation_comes_in_on_top_and_the_selection_stays` |
| `MainViewModel.ToggleConversationAsync` | `toggle_conversation()` (`core/mail/main.rs`) | `core/mail/main.rs`: `opening_a_conversation_lists_its_messages_under_it`, `a_conversation_listed_with_its_messages_opens_without_asking`, `opening_a_conversation_lists_its_messages_without_their_text` |
| `MainViewModel.RefreshAsync` | `refresh()` (`core/mail/main.rs`) | `core/mail/connection.rs`: `a_refused_password_while_connected_stops_everything_and_asks_again` |
| `MainViewModel.LoadMoreAsync` | `load_more()` (`core/mail/main.rs`) | `core/mail/main.rs`: `more_messages_load_under_the_first_page`; `core/mail/connection.rs`: `load_more_keeps_the_selected_message` |
| `MainViewModel.NewMail` | `new_mail()` (`core/mail/main.rs`); Ctrl+N ve "Yeni posta" `app/mail/mod.rs` `compose_for` | `app/mail/mod.rs`: `shortcuts_open_compose_only_when_there_is_something_to_answer`; gerçek pencere: `compose_probe -- window` |
| `MainViewModel.GetPhotoAsync()` | `DirectoryPhotos::get` (`core/session.rs`); satırda `app/mail/mod.rs` önbelleği | `core/session.rs`: `a_photo_is_looked_up_once_per_address`, `no_lookup_for_what_is_not_an_address` |
| `MainViewModel.GetAccountPersonAsync()` | Ayrı üye yok: hesap adı `load_account_name` (`core/mail/main.rs`), resmi oturumun `DirectoryPhotos`'u ile klasör bölmesinin başında okunur | `core/mail/main.rs`: `the_account_name_is_the_address_when_the_directory_knows_no_one`; `core/session.rs`: `a_photo_is_looked_up_once_per_address` |
| `MainViewModel.NewMailTo()` | `MainViewModel::new_mail_to` (`core/mail/main.rs`); kartın "E-posta gönder" ve "Dosya gönder" düğmeleri (`app/shell.rs` `card_actions`) | `core/mail/main.rs`: `a_new_message_to_a_person_with_files` |
| `MainViewModel.IsDraftsFolder` | `MailState::is_drafts_folder()` (`core/mail/list.rs`) | doğrudan test yok — klasörün `well_known`'ını okur; "Taslağı düzenle" düğmesi `MailState::can_edit_draft()`'e bağlı (`core/mail/list.rs`) |
| `MainViewModel.EditDraft` | `edit_draft()` (`core/mail/main.rs`); listede çift tıklama `app/mail/list.rs` | `core/mail/main.rs`: `edit_draft_only_in_drafts` |
| `MainViewModel.Reply` | `reply()` (`core/mail/main.rs`); kısayol `app/mail/mod.rs` `compose_for` | `core/mail/main.rs`: `replying_starts_from_the_open_message`, `nothing_to_reply_to_without_an_open_message`; `app/mail/mod.rs`: `shortcuts_open_compose_only_when_there_is_something_to_answer` |
| `MainViewModel.ReplyAll` | `reply_all()` (`core/mail/main.rs`); kısayol `app/mail/mod.rs` `compose_for` | `core/mail/main.rs`: `replying_starts_from_the_open_message`, `nothing_to_reply_to_without_an_open_message`; `app/mail/mod.rs`: `shortcuts_open_compose_only_when_there_is_something_to_answer` |
| `MainViewModel.Forward` | `forward()` (`core/mail/main.rs`); kısayol `app/mail/mod.rs` `compose_for` | `core/mail/main.rs`: `replying_starts_from_the_open_message`, `nothing_to_reply_to_without_an_open_message`; `app/mail/mod.rs`: `shortcuts_open_compose_only_when_there_is_something_to_answer` |
| `MainViewModel.ToggleReadAsync` | `toggle_read()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `toggle_read_marks_the_selection_read_or_all_read_unread` |
| `MainViewModel.MarkReadAsync` | `mark_read()` (`core/mail/actions.rs`) | `core/mail/main.rs`: `never_mode_does_not_mark_read`; `core/mail/actions.rs`: `mark_read_and_unread_send_only_the_rows_that_change` |
| `MainViewModel.MarkUnreadAsync` | `mark_unread()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `mark_read_and_unread_send_only_the_rows_that_change`, `marking_a_message_already_gone_elsewhere_is_not_an_error` |
| `MainViewModel.MarkReadFromNotificationAsync()` | `mark_read_from_notification()` (`core/mail/from_notification.rs`) | `core/mail/from_notification.rs`: `mark_as_read_on_a_notification_updates_the_row`, `mark_as_read_on_a_notification_for_a_message_not_in_the_list_asks_the_server` |
| `MainViewModel.RespondFromNotificationAsync()` | `respond_from_notification()` (`core/mail/from_notification.rs`) | `core/mail/from_notification.rs`: `an_invitation_is_answered_from_its_notification` |
| `MainViewModel.InvitationForNotificationAsync()` | `invitation_for_notification()` (`core/mail/from_notification.rs`) | `core/mail/from_notification.rs`: `a_slow_invitation_makes_a_plain_notification` |
| `MainViewModel.DeleteFromNotificationAsync()` | `delete_from_notification()` (`core/mail/from_notification.rs`) | `core/mail/from_notification.rs`: `delete_on_a_notification_leaves_the_selection_alone` |
| `MainViewModel.RespondToMeetingAsync` | `MainViewModel::respond_to_meeting` (`core/mail/actions.rs`) | `demo/calendar_tests.rs`: `answering_from_a_plain_row_takes_it_off_the_list`, `answering_from_a_conversation_row_reloads_the_list` |
| `MainViewModel.RemoveFromCalendarAsync` | `MainViewModel::remove_from_calendar` (`core/mail/actions.rs`) | `demo/calendar_tests.rs`: `opening_a_cancellation_shows_its_band_and_removing_the_meeting_says_so` |
| `MainViewModel.DownloadAttachmentAsync()` | `download_attachment()` (`core/mail/main.rs`) | `core/mail/main.rs`: `an_attachment_is_downloaded_as_the_server_sends_it` |
| `MainViewModel.BackgroundRefreshAsync()` | `background_refresh()` (`core/mail/connection.rs`) | `core/mail/actions.rs`: `mail_brought_back_to_the_inbox_is_not_new_mail`; `core/mail/connection.rs`: `new_mail_arriving_keeps_the_selected_message`, `mail_read_or_gone_elsewhere_follows_in_the_list`, `a_refused_password_while_connected_stops_everything_and_asks_again` |
| `MainViewModel.SendReceiveAsync` | `send_receive()` (`core/mail/connection.rs`) | `core/mail/connection.rs`: `a_refused_password_while_connected_stops_everything_and_asks_again`, `send_receive_says_what_went_wrong_and_the_next_check_takes_it_away`, `a_check_cut_off_during_the_secure_handshake_goes_quietly_offline` |
| `MainViewModel.IsReorderingList` | XAML'e özgü (WinUI liste yeniden sıralama) — Görev 9 kararı | — (bu aşamada yok) |
| `MainViewModel.RowsUpdated` | XAML'e özgü (WinUI koleksiyon olayı; Dioxus durumdan çizer) | — (bu aşamada yok) |
| `MainViewModel.ConcernsMail()` | `concerns_mail()` (`core/mail/connection.rs`) | `core/mail/connection.rs`: `only_mail_changes_call_for_a_check` |
| `MainViewModel.GoToInboxAsync` | `go_to_inbox()` (`core/mail/main.rs`); Ctrl+Shift+I `app/shell.rs` | `app/shortcuts.rs`: `mail_shortcuts_map_like_windows` |
| `MainViewModel.OpenInboxMessageAsync()` | `open_inbox_message()` (`core/mail/from_notification.rs`) | `core/mail/from_notification.rs`: `a_clicked_notification_opens_its_message_from_another_folder` |

### `MeetingInvitationViewModel.cs` (Aşama 4a)

| C# üyesi | Rust | Testler |
|---|---|---|
| `MeetingInvitationViewModel` | `MeetingBand` (`core/calendar/band.rs`); şerit `app/mail/meeting.rs` | `core/calendar/band.rs`: hepsi |
| `MeetingReply`, `ResponseOf`, `IsReply`, `ReplyText`, `ReplyDotStyle`, `ReplyGlyph` | `MeetingReply`, `reply_response_of()`, `is_reply()`, `reply_text()`, `reply_kind()`; simge `meeting::reply_icon()` | `core/calendar/band.rs`: `a_reply_is_known_by_its_class`, `other_messages_are_no_replies`, `the_band_says_who_answered_what_and_offers_nothing_to_do`, `tentative_and_declined_answers_read_as_such` |
| `IsCancellation`, `CanRemoveFromCalendar`, `MarkRemovedFromCalendar` | `is_cancellation()`, `can_remove_from_calendar()`, `mark_removed_from_calendar()`, `is_removed_from_calendar()` | `core/calendar/band.rs`: `while_the_meeting_is_in_the_calendar_the_band_offers_to_remove_it`, `a_meeting_already_off_the_calendar_shows_as_removed` |
| `IsInvitation`, `Response`, `IsAnswered`, `ShowButtons`, `AnsweredText`, `ChangeResponseCommand` | `is_invitation()`, `response()`, `is_answered()`, `show_buttons()`, `answered_text()`, `change_response()` | `core/calendar/band.rs`: `an_answer_given_elsewhere_shows_instead_of_the_buttons_until_changed`, `not_answered_yet_shows_the_buttons`, `an_invitation_still_asks_for_an_answer` |
| `DayOpacity`, `MonthText`, `DayText`, `WhenText`, `DurationText`, `PlaceText`, `HasPlace`, `ShowStatus`, `Status`, `AccessibleName` | aynı adlar, snake_case | `core/calendar/band.rs`: `the_band_reads_when_and_how_long` |
| `CalendarItemId`, `CalendarStart` | `calendar_item_id()`, `calendar_start()`; `MailEvent::ShowInCalendar` | `core/calendar/band.rs`: `a_recurring_meetings_calendar_item_is_found_by_time_and_organizer`; `demo/calendar_tests.rs`: `show_in_calendar_tells_the_app_the_meeting_and_its_start`; `calendar_probe`: `show_in_calendar_selects_the_meeting` |

### `MeetingLink.cs` (Aşama 4a)

| C# üyesi | Rust | Testler |
|---|---|---|
| `MeetingLink.Find()` | `find_meeting_link()` (`core/calendar/link.rs`) | `core/calendar/link.rs`: hepsi |
| `MeetingLink.ParseHosts()` | `link::parse_hosts()`; tercihlerdeki `meeting_hosts` (Ayarlar > Takvim'de düzenlenir: `app/settings/calendar.rs`) | `core/calendar/link.rs`: `only_meeting_services_count_and_the_organizations_own_hosts_can_be_added` |

### `MeetingPrep.cs` (Aşama 4a)

| C# üyesi | Rust | Testler |
|---|---|---|
| `AttendanceKind`, `AttendancePill`, `AttendeeMark` | aynı adlar (`core/calendar/format.rs`, `core/calendar/prep.rs`); renkler `.att-dot.*` | `core/calendar/prep.rs`: `attendance_as_pills`, `marks_name_the_organizer_and_you`; `app/lib.rs`: `every_attendance_kind_has_its_colors` |
| `AttendanceText`, `AttendancePills`, `PendingText` | `attendance_text()`, `attendance_pills()`, `pending_text()` | `core/calendar/prep.rs`: `attendance_counts_without_the_organizer_and_zeros`, `who_declined_and_who_has_not_answered`, `the_name_budget_is_shared_between_declined_and_silent` |

### `MeetingText.cs` (Aşama 4a)

| C# üyesi | Rust | Testler |
|---|---|---|
| `Month()`, `Day()`, `When()`, `Duration()`, `RelativeDay()` | `month_abbrev()`, `day_number()`, `when()`, `meeting_duration()`, `relative_day()` (`core/calendar/format.rs`) | `core/calendar/format.rs`: `the_band_says_when_and_where_the_meeting_is`, `an_all_day_meeting_says_so_without_a_duration`, `a_meeting_into_the_next_day_names_both_days`, `the_month_is_short_and_in_capitals`, `today_and_tomorrow_are_named` |
| `TimeStatus` (`Of`, `IsFree`, `StatusText`, `ConflictSubject`, `ConflictDetail`) | `TimeStatus` (`core/calendar/format.rs`) | `core/calendar/format.rs`: `the_time_is_free_when_only_the_meeting_itself_and_free_time_are_there`, `a_conflict_names_the_first_event_and_counts_the_rest`, `declined_cancelled_and_free_events_leave_the_time_free` |
| `StatusDotStyle` | `.st-dot.free` / `.st-dot.conflict` (`app/assets/app.css`) | — (görsel; önizleme) |

### `MergedSearch.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MergedSearch` | `MergedSearch` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first`, `a_search_in_all_folders_skips_deleted_items_junk_and_the_outbox_with_their_subfolders` |
| `MergedSearch.FolderPageSize` | `FOLDER_PAGE_SIZE` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.Folder` | `folder()` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first`, `a_search_in_all_folders_skips_deleted_items_junk_and_the_outbox_with_their_subfolders`, `a_search_in_all_folders_shows_where_each_result_is` |
| `MergedSearch.Waiting` | `MergedSearch` kaynaklarının `waiting` kuyruğu (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.Offset` | kaynak başına sayfa konumu (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.Total` | kaynak başına toplam (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.Done` | kaynağın `done` bayrağı (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.NeedsMore` | `needs_more()` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.TotalCount` | `total_count()` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.HasMore` | `has_more()` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `MergedSearch.NextAsync()` | `next()` (`core/mail/search.rs`) | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |

### `MessageGroups.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MessageGroup` | `groups::runs()` ile `(GroupKey, aralık)` (`core/format/groups.rs`) — Görev 2 kararı | `core/format/groups.rs`: `rows_fall_under_their_day_in_list_order` |
| `MessageGroup.ToString()` | XAML'e özgü (WinUI erişilebilirlik adı; başlık metni `group_title()`) | `core/format/groups.rs`: `a_message_goes_under_its_day` |
| `MessageGroups` | `groups::runs()` (`core/format/groups.rs`) — Görev 2 kararı | `core/format/groups.rs`: `rows_fall_under_their_day_in_list_order`, `after_midnight_the_same_rows_get_new_headings`, `an_empty_list_has_no_headings` |
| `MessageGroups.now` | `now()` (`core/format/groups.rs`) | `core/format/groups.rs`: `a_message_goes_under_its_day`, `rows_fall_under_their_day_in_list_order` |
| `MessageGroups.Groups` | `MailState::groups()` (`core/mail/list.rs`) | `core/mail/list.rs`: `rows_go_under_day_headings_and_messages_under_their_conversation` |
| `MessageGroups.IsMovingRows` | XAML'e özgü (WinUI koleksiyon aynalaması) — Görev 2 kararı | — (bu aşamada yok) |
| `MessageGroups.Pause()` | XAML'e özgü (WinUI koleksiyon aynalaması) — Görev 2 kararı | — (bu aşamada yok) |
| `MessageGroups.Resume()` | XAML'e özgü (WinUI koleksiyon aynalaması) — Görev 2 kararı | — (bu aşamada yok) |
| `MessageGroups.Sync()` | XAML'e özgü (WinUI koleksiyon aynalaması; Dioxus her çizimde `runs()`'dan alır) — Görev 2 kararı | — (bu aşamada yok) |
| `MessageGroups.RowsMoved` | XAML'e özgü (WinUI koleksiyon olayı) — Görev 2 kararı | — (bu aşamada yok) |

### `MoveTargets.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MoveEntry` | `MoveEntry` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveEntry.IsFolder` | `is_folder()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveEntry.IsHeader` | `is_header()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveEntry.Text` | `text()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveEntry.Glyph` | XAML'e özgü (Segoe simgesi; `app/mail/move_picker.rs` seçer) | — (görsel) |
| `MoveEntry.IndentWidth` | `indent_width()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveEntry.ToString()` | XAML'e özgü (WinUI erişilebilirlik adı) | — (ayrı test gerekmez) |
| `MoveTargets` | `mail::move_targets` modülü: `all`, `entries`, `remember` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to`, `folders_starting_with_the_words_come_first` |
| `MoveTargets.RecentKept` | `RECENT_KEPT` (`core/mail/move_targets.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone` |
| `MoveTargets.All()` | `all()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveTargets.Recent()` | `recent()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveTargets.Matching()` | `matching()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `folders_starting_with_the_words_come_first` |
| `MoveTargets.Entries()` | `entries()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `MoveTargets.Remember()` | `remember()` (`core/mail/move_targets.rs`) | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |

### `NotificationService.cs` (uygulama; Aşama 7)

| C# üyesi | Rust | Testler |
|---|---|---|
| `Register()`, `Unregister()` | `notices::desktop()` (`app/notices.rs`), `DbusNotifier::connect()` (`app/desktop/notify_dbus.rs`); oturum `NoticeSession::start`, bırakılınca kapanır | `app/desktop/notify_dbus.rs`: `a_notice_reaches_the_server_and_its_action_comes_back`, `capabilities_are_read_from_the_servers_list` |
| `ShowNewMail()` | `NotificationCenter::new_mail()` (`core/notifications/center.rs`), metin `content::new_mail()` | `core/notifications/center.rs`: `new_mail_is_shown_unless_notifications_are_off`, `quiet_hours_hold_back_all_but_high_importance`; `core/notifications/content.rs`: `one_message_says_who_what_and_offers_read_and_delete`, `several_messages_count_and_name_three_senders`; `app/notices.rs`: `new_mail_reaches_the_desktop_and_reading_it_takes_the_notice_away` |
| `RemoveReadMail()` | `NotificationCenter::messages_read()` | `core/notifications/center.rs`: `a_notice_goes_once_all_its_messages_are_read` |
| `ShowReminder()`, `RemoveReminder()` | `NotificationCenter::reminder_due()`, `reminder_gone()`; metin `content::reminder()` | `core/notifications/center.rs`: `reminders_follow_their_own_switch`, `a_reminder_gone_elsewhere_closes_its_notice`; `core/notifications/content.rs`: `a_reminder_says_how_long_until_and_lists_join_snooze_dismiss_prepare` |
| `ShowInfo()` | `NotificationCenter::info()`; oturum dışında `notices::tell()` | `app/notices.rs`: `a_plain_notice_reports_its_own_click_with_its_token` |
| `SetBadge()` | `desktop::badge::set()` (Unity LauncherEntry) | `app/desktop/badge.rs`: `the_badge_caps_at_ninety_nine_and_hides_at_zero` |
| `HandleActivation()`, `HandleLaunch()` | `NotificationCenter::event()` → `Activation`; pencere gerektirenler `shell::show_notice` | `core/notifications/center.rs`: `buttons_become_commands_and_close_their_notice`, `a_click_opens_the_message_or_the_inbox`, `an_event_for_an_unknown_notice_is_ignored`; `app/notices.rs`: `buttons_act_without_the_window`, `a_click_asks_the_window_to_open_the_message` |
| `TryTakeLaunchMailAction()`, `TryTakeLaunchInviteAction()`, `TryTakeLaunchReminderAction()`, `TryTakeLaunchRequest()` | yok: Linux'ta bildirim, gönderen süreçle ölür; kapalı uygulamayı bildirimden başlatma yok (tasarım) | — |

### `NotificationText.cs` (Aşama 7)

| C# üyesi | Rust | Testler |
|---|---|---|
| `Clean()` | `clean()` (`core/notifications/text.rs`) | `core/notifications/text.rs`: `control_characters_are_left_out`, `what_is_allowed_stays_as_it_is` |
| `Shorten()` | `shorten()` | `core/notifications/text.rs`: `shortening_never_splits_an_emoji`, `shortening_keeps_a_joined_emoji_whole_or_leaves_it_out`, `short_text_is_not_shortened_and_is_cleaned` |

### `PersonCardViewModel.cs` (Aşama 5)

| C# üyesi | Rust | Testler |
|---|---|---|
| `LoadAsync`, `Address`, `Person`, `IsLoading`, `ErrorMessage` | `load()`, `PersonCardState::{address, person, is_loading, error_message}` (`core/contacts/card.rs`) | `core/contacts/card.rs`: `a_failed_lookup_says_why` |
| `IsInDirectory`, `Title`, `Organization` | `PersonCardState::{is_in_directory(), title(), organization(), shows_not_in_directory()}` | `core/contacts/card.rs`: `an_outside_address_says_it_is_not_in_the_directory` |
| `Managers`, `IsLoadingManagers` | `PersonCardState::{managers, is_loading_managers}` | `core/contacts/card.rs`: `card_walks_the_manager_chain_to_the_top`, `card_stops_when_the_directory_loops` |
| `Members`, `IsLoadingMembers` | `PersonCardState::{members, is_loading_members, shown_members(), more_members()}` | `core/contacts/card.rs`: `a_group_card_shows_its_members_instead_of_a_day_or_an_organization`, `many_members_end_in_a_count_of_the_rest` |
| `AutomaticReply`, `AutomaticReplyTitle`, `AutomaticReplyText` | `PersonCardState::{automatic_reply, automatic_reply_title(), automatic_reply_text()}` | `core/contacts/card.rs`: `a_person_card_shows_the_automatic_reply` |
| `TodayStatus`, `TodayKind`, `TodayPill`, `IsLoadingToday`, `Now`, `TodayStatusText`, `TodayStatusKind` | `PersonCardState::{today, is_loading_today}`, `today_status_text()`, `today_status_kind()`; saat oturumun `Clock`'u | `core/contacts/card.rs`: `the_day_is_asked_from_local_midnight_and_shown_as_a_pill`, `today_reads_as_busy_away_or_free_with_the_time_that_matters`, `today_ignores_what_is_not_today`, `today_is_colored_by_what_the_person_is_doing_now` |

### `QuietHours.cs` (Aşama 7)

| C# üyesi | Rust | Testler |
|---|---|---|
| `IsQuiet()`, `NeedsCalendar()`, `ToNotify()`, `IsBusy()` | `is_quiet()`, `needs_calendar()`, `to_notify()`, `is_busy()` (`core/notifications/quiet.rs`) | `core/notifications/quiet.rs`: bütün `QuietHoursTests` karşılıkları (aşağıda) |

### `ReadingCache.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `ReadingCache` | `ReadingCache` (`core/mail/cache.rs`) | `core/mail/cache.rs`: `the_cache_keeps_the_messages_used_last`, `a_message_larger_than_the_whole_cache_is_not_kept` |
| `Entry` | `entry()` (`core/mail/cache.rs`) | `core/mail/cache.rs`: `the_cache_keeps_the_messages_used_last`, `the_cache_stays_under_its_size_counting_inline_pictures`, `a_message_larger_than_the_whole_cache_is_not_kept` |
| `Entry.Count` | `Entry::size()` (gövde ve satır içi resim karakterleri) (`core/mail/cache.rs`) | `core/mail/cache.rs`: `the_cache_stays_under_its_size_counting_inline_pictures` |
| `Entry.Contains()` | `contains()` (`core/mail/cache.rs`) | `core/settings.rs`: `settings_round_trip_through_json`, `a_broken_settings_file_gives_empty_settings`, `preferences_round_trip_with_enum_names`; `core/login.rs`: `connect_with_remember_saves_the_password_only_in_the_store`; `core/format/avatar.rs`: `initials_colors_follow_the_theme`; `core/theme.rs`: `shared_nine_keys_stay_rrggbb`, `a_bad_color_names_its_key`, `css_variables_name_every_key`; `core/message_html/dark.rs`: `white_backgrounds_become_the_page`, `outlook_style_blocks_and_body_link_colors_are_adapted`, `transparency_is_kept`; `core/message_html.rs`: `a_hostile_body_runs_nothing_and_loads_nothing_remote`, `cid_images_are_served_from_the_app_protocol`, `dark_scheme_is_offered_only_when_asked`; `core/format/file_kind.rs`: `file_tags_take_the_office_colors`; `core/mail/folders.rs`: `a_closed_folder_shows_its_subfolders_unread_mail`; `core/mail/items.rs`: `a_conversation_with_several_messages_opens_in_the_list`, `meeting_rows_say_what_they_are`, `the_body_starts_with_a_header_only_printing_shows`; `core/mail/attachments.rs`: `attachment_file_names_stay_inside_the_folder_and_do_not_collide`; `core/mail/main.rs`: `subfolders_hide_and_show_and_the_choice_is_kept`, `closing_the_folder_around_the_open_one_opens_it_and_opening_a_hidden_one_shows_it`, `a_conversation_listed_with_its_messages_opens_without_asking`; `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is`; `core/preferences.rs`: `the_system_title_bar_is_off_unless_chosen` |
| `Entry.Get()` | `get()` (`core/mail/cache.rs`) | `core/mail/cache.rs`: `the_cache_keeps_the_messages_used_last`, `the_cache_stays_under_its_size_counting_inline_pictures`, `a_message_larger_than_the_whole_cache_is_not_kept` |
| `Entry.Put()` | `put()` (`core/mail/cache.rs`) | `core/mail/cache.rs`: `the_cache_keeps_the_messages_used_last`, `the_cache_stays_under_its_size_counting_inline_pictures`, `a_message_larger_than_the_whole_cache_is_not_kept` |
| `Entry.Rekey()` | `rekey()` (`core/mail/cache.rs`) | `core/mail/cache.rs`: `a_kept_message_moves_to_its_new_key_and_conversations_take_the_new_read_state` |
| `Entry.SetRead()` | `set_read()` (`core/mail/cache.rs`) | `core/mail/cache.rs`: `a_kept_message_moves_to_its_new_key_and_conversations_take_the_new_read_state` |
| `Entry.Clear()` | `clear()` (`core/mail/cache.rs`) | `core/mail/list.rs`: `an_empty_folder_leaves_the_reading_pane_blank`; `core/mail/actions.rs`: `emptying_deleted_items_clears_it_and_ends_undo`; `core/mail/connection.rs`: `the_offline_strip_clears_when_the_server_answers_again`, `closing_the_error_bar_clears_it` |

### `RecipientTokens.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `RecipientMark` | `RecipientMark` (`core/compose/recipients.rs`) | `core/compose/recipients.rs`: `warnings_mark_their_pills` |
| `RecipientTokens.Split()`, `Join()` | `split()`, `join()` | `core/compose/recipients.rs`: `text_becomes_pills_and_back`, `a_typed_word_that_is_no_address_stays_text`, `a_name_with_a_comma_survives_pills_and_back` |
| `RecipientTokens.TryParse()` | `try_parse()` | `core/compose/recipients.rs`: `typed_text_becomes_a_pill_only_as_an_address` |
| `RecipientTokens.SameAddresses()` | `same_addresses()` | `core/compose/recipients.rs`: `same_addresses_ignore_order_names_and_case` |
| `RecipientTokens.FindNameAsync()`, `SuggestAsync()` | `ComposeViewModel::find_name()`, `suggest_recipients()` (`core/compose/view_model.rs`) | `core/compose/view_model.rs`: `a_typed_address_takes_the_directory_name_but_never_its_own_address_as_a_name`, `suggestions_are_asked_for_the_last_name_typed_from_two_letters` |
| `RecipientTokens.Marks()` | `marks()` | `core/compose/recipients.rs`: `warnings_mark_their_pills` |
| `RecipientPillViewModel`, `FromText()`, `Address`, `IsAddress` | `RecipientPill`, `from_text()`, `address`, `is_address` | `core/compose/recipients.rs`: `a_word_that_is_no_address_becomes_a_warned_pill_when_ended`, `typed_text_becomes_a_pill_only_as_an_address` |
| `NeedsName`, `SetName()` | `needs_name()`, `set_name()` | `core/compose/recipients.rs`: `a_found_name_replaces_only_a_bare_address` |
| `HasWarning`, `IsExternal`, `ShowInitials` | `has_warning()`, `is_external()`, `shows_initials()` | `core/compose/recipients.rs`: `a_picked_suggestion_and_marks`, `a_word_that_is_no_address_becomes_a_warned_pill_when_ended` |
| `Display`, `Tooltip` | XAML'e özgü: etiket `address.display()`, ipucu adres (`app/compose/recipient_box.rs`) | doğrudan test yok — görünüm |
| etiket kutusunun tuşları (`RecipientBox.xaml.cs`) | `RecipientField::{from_value, value, type_text, commit, backspace, remove, add, apply_marks}` | `core/compose/recipients.rs`: `typing_a_semicolon_makes_pills_and_keeps_the_rest`, `enter_makes_a_pill_only_of_an_address`, `backspace_removes_the_last_pill_only_when_nothing_is_typed`; gerçek pencere: `compose_probe` |
| etikete tıklayınca kişi kartı (`RecipientBox.xaml.cs`) | `RecipientBox` `on_pill_open` (`app/compose/recipient_box.rs`): etiketin adı kişi kartını açar (yazma penceresi ve etkinlik diyaloğu) | `postaci-app/src/lib.rs`: `recipient_box::a_pill_opens_the_card_when_asked` |

### `ReminderTiming.cs` (Aşama 7)

| C# üyesi | Rust | Testler |
|---|---|---|
| `StartsIn()` | `starts_in()` (`core/reminders/timing.rs`) | `core/reminders/timing.rs`: `the_reminder_says_how_long_until_the_start`, `the_time_until_the_start_does_not_depend_on_the_zones_it_comes_in` |
| `SnoozeDelay()` (ve seçenek listesi) | `snooze_delay()`, `snooze_choices()`, `default_snooze()` | `core/reminders/timing.rs`: `a_meeting_ahead_snoozes_until_minutes_before_it_starts`, `a_meeting_under_way_or_a_task_snoozes_for_a_while`, `the_snooze_button_takes_the_default_choice` |

### `ReminderWatcher.cs` (Aşama 7)

| C# üyesi | Rust | Testler |
|---|---|---|
| `DueReminder.Key`, `KeyOf()` | `DueReminder::key()`, `key_of()` (`core/reminders/mod.rs`) | `core/reminders/watcher.rs`: `a_reminder_is_shown_once_even_when_exchange_moves_its_time_and_not_again_after_dismissing` |
| `Interval`, `Now` | `INTERVAL`; saat oturumun `Clock`'u | `core/reminders/watcher.rs`: `reminders_stop_checking_once_the_password_is_refused` |
| `RunAsync()`, `CheckAsync()` | `run()`, `check()` (`core/reminders/watcher.rs`); olaylar `events()` | `core/reminders/watcher.rs`: `due_reminders_are_reported_once_with_their_meeting_and_come_back_after_snoozing`, `a_reminder_dismissed_elsewhere_is_gone`, `reminders_of_events_that_are_over_and_of_tasks_are_left_alone`, `without_the_details_the_meeting_address_comes_from_the_location`, `attendance_says_how_attendees_answered` |
| `DismissAsync()`, `SnoozeAsync()` | `dismiss()`, `snooze()` | `core/reminders/watcher.rs`: `due_reminders_are_reported_once_with_their_meeting_and_come_back_after_snoozing`; `demo/reminders_tests.rs`: `dismissed_and_snoozed_reminders_are_remembered` |

### `SearchQuery.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MailFilter` | `MailFilter`, `MailFilters` (`core/mail/list.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for`, `quick_filters_narrow_the_list_and_the_title_says_so` |
| `SearchQuery` | `MailState::server_query()` ve `search.rs` sorgu kurma (`core/mail/list.rs`, `core/mail/search.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for`, `only_plain_words_are_marked`, `words_are_marked_where_a_word_starts` |
| `SearchQuery.Build()` | `build()` (`core/mail/search.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for` |
| `SearchQuery.FilterNames()` | `filter_names()` (`core/mail/search.rs`) | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for` |
| `SearchQuery.HighlightTerms()` | `highlight_terms()` (`core/mail/search.rs`) | `core/mail/search.rs`: `only_plain_words_are_marked`, `a_search_in_all_folders_shows_where_each_result_is`, `another_folder_ends_the_search` |
| `SearchQuery.HighlightRanges()` | `highlight_ranges()` (`core/mail/search.rs`) | `core/mail/search.rs`: `words_are_marked_where_a_word_starts` |

### `SettingsSearch.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `SettingsSearch.Matches()` | `settings_page::search::matches()` (`core/settings_page/search.rs`) | `core/settings_page/tests.rs`: `matches_regardless_of_case_and_turkish_letters`, `a_match_in_the_description_counts`, `every_word_must_appear`, `an_empty_query_matches_nothing`, `missing_texts_are_skipped` |
| `SettingsSearch.MatchRanges()` | `match_ranges()` (`core/settings_page/search.rs`); `<mark>` ile `app/settings/search.rs` | `core/settings_page/tests.rs`: `the_searched_words_are_marked_in_a_result_even_without_turkish_letters` |
| `SettingsSearch.Fold()` | `fold()` (`core/settings_page/search.rs`) | `core/settings_page/tests.rs`: `fold_maps_turkish_letters` |
| `SettingsPage.Sections.cs` (sonuç listesi) | `search()`, `SearchResult`, `MAX_RESULTS` (`core/settings_page/search.rs`); kartlar `layout::section()` | `core/settings_page/tests.rs`: `results_say_where_the_setting_is`, `the_account_card_is_found_by_its_address_and_description`, `a_shortcut_is_found_by_its_keys_and_action`, `no_more_than_twelve_results`, `every_card_of_the_xaml_is_in_its_section` |

### `SettingsViewModel.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `SettingsViewModel` | `SettingsViewModel` (`core/settings_view.rs`); sayfa `app/settings/` | `core/settings_view_tests.rs` |
| `RefreshIntervals`, `UiTextScales`, `ReadingZooms`, `ComposeFontSizes`, `Languages` | `REFRESH_INTERVALS`, `UI_TEXT_SCALES`, `READING_ZOOMS`, `COMPOSE_FONT_SIZES`, `LANGUAGES` | `core/settings_view_tests.rs`: `an_unknown_refresh_interval_is_the_first_choice`, `an_unknown_language_is_the_system` |
| `DefaultFontLabel`, `FontChoices` | `font_choices()`, `set_fonts()`; liste `font_list::installed()` (`fc-list`) | `core/settings_view_tests.rs`: `font_choices_map_default_label_and_flag_restart_for_interface_changes`, `fc_list_output_becomes_a_sorted_font_list` |
| `Preferences` | `preferences()` | `core/settings_view_tests.rs`: `indexes_write_their_preferences` |
| `Colors` | `ColorSetEditor` (`core/theme/editor.rs`), kabukta kurulur | `core/theme/editor.rs` |
| `AutoReply` | `AutoReplyViewModel` (`core/auto_reply.rs`), kabukta kurulur | `core/auto_reply.rs` |
| `Startup`, `CanStartWithWindows`, `StartWithWindows`, `LoadStartupAsync()` | `with_startup()`, `can_start_at_login()`, `start_at_login()`, `set_start_at_login()`, `load_startup()` (`core/settings_view.rs`); kart `LinuxCards.start_at_login` ile, demo'da yok | `core/settings_view_tests.rs`: `start_at_login_is_applied_through_its_service`; `core/settings_page/tests.rs`: `start_at_login_is_hidden_without_a_service`; `postaci-app/src/lib.rs`: `settings_page::start_at_login_shows_with_a_service_and_not_in_the_demo` |
| `MinimizeToTray`, `MonochromeTrayIcon` | tercih anahtarları (`app/settings/controls.rs`); tepsi yoksa kapalı ve devre dışı (`without_tray()`, `tray_available()`); davranış `app/window.rs` `close_action`, `app/tray.rs` | `postaci-app/src/lib.rs`: `settings_page::a_switch_says_on_or_off`, `settings_page::tray_settings_are_off_without_a_tray`; `app/window.rs`: `closing_hides_to_the_tray_once_with_a_hint`; `app/tray.rs`: `monochrome_uses_the_symbolic_envelope`; `preferences.rs`: `the_tray_icon_is_monochrome_unless_chosen` |
| `AlwaysShowRemoteImages`, `DarkMessageBodies`, `ShowNotifications`, `QuietHoursEnabled`, `QuietWeekends`, `QuietInMeetings`, `NotifyHighImportance`, `AttachmentReminder`, `ShowReminders`, `ShowSenderPhotos` | `UserPreferences` alanları, anahtar tablosu `app/settings/controls.rs` | `postaci-app/src/lib.rs`: `settings_page::a_switch_says_on_or_off`, `quiet_hours_are_off_while_notifications_are_off` |
| `MarkAsReadIndex`, `IsDelayEnabled`, `MarkAsReadDelaySeconds` | `mark_as_read_index()`, `is_delay_enabled()`, `set_mark_as_read_delay()` | `core/settings_view_tests.rs`: `the_delay_box_takes_one_to_a_hundred_and_twenty`; `postaci-app/src/lib.rs`: `settings_page::the_delay_box_shows_only_for_after_a_delay` |
| `RefreshIndex` | `refresh_index()` | `core/settings_view_tests.rs`: `an_unknown_refresh_interval_is_the_first_choice` |
| `QuietStartTime`, `QuietEndTime`, `QuietHoursSummary` | `quiet_start()`, `quiet_end()`, `quiet_hours_summary()` | `core/settings_view_tests.rs`: `quiet_hours_show_off_or_their_range`, `quiet_times_are_stored_as_hours_and_minutes_and_default_when_unreadable` |
| `SignatureHtml`, `SaveSignature()` | `signature_html()`, `save_signature()`; düzenleyici `EditorHost::signature()` (`app/compose/editor.rs`) | `core/settings_view_tests.rs`: `the_signature_is_saved_only_when_it_changed`, `the_editor_opens_an_old_plain_signature_as_html`; `postaci-app/src/compose/editor.rs`: `a_signature_picture_stays_in_the_text` |
| `MeetingHosts` | `set_meeting_hosts()` | `postaci-app/src/lib.rs`: `settings_page::meeting_hosts_show_their_value_and_hint` |
| `ThemeIndex`, `MessageDensityIndex`, `FolderDensityIndex`, `LanguageIndex` | `theme_index()`, `message_density_index()`, `folder_density_index()`, `language_index()`; Linux'a özgü `title_bar_index()` | `core/settings_view_tests.rs`: `indexes_write_their_preferences`, `the_title_bar_needs_a_restart` |
| `UiFontChoice`, `UiTextScaleIndex`, `ReadingFontChoice`, `ReadingFontOverride`, `ReadingZoomIndex`, `ComposeFontChoice`, `ComposeFontSizeIndex` | aynı adlı okuyucu ve `set_` yazıcılar | `core/settings_view_tests.rs`: `font_choices_map_default_label_and_flag_restart_for_interface_changes` |
| `InterfaceSummary`, `ReadingSummary`, `ComposeSummary`, `ZoomLabel()` | `interface_summary()`, `reading_summary()`, `compose_summary()`, `zoom_label()` | `core/settings_view_tests.rs`: `closed_cards_show_what_is_chosen`, `zoom_labels_follow_the_interface_language` |
| `IsRestartNeeded`, `IsLanguageRestartNeeded` | `is_restart_needed()`, `is_language_restart_needed()`, Linux'a özgü `is_title_bar_restart_needed()`; açılış değerleri `started_with()` | `core/settings_view_tests.rs`: `the_title_bar_needs_a_restart`, `restarts_compare_with_how_the_app_started_not_with_the_sign_in`; `postaci-app/src/lib.rs`: `settings_page::the_language_restart_bar_shows_after_a_change`, `the_title_bar_restart_bar_shows_after_a_change` |
| `RestartRequested`, `RestartCommand` | `restart()` → `SettingsNotice::RestartRequested`; `app/restart.rs` | `core/settings_view_tests.rs`: `a_failed_restart_is_told_until_closed` |
| `AccountEmail`, `ServerUrl`, `AccountName`, `AccountDescription`, `GetAccountPhotoAsync()` | `account_email()`, `server_url()`, `account_name()`, `account_description()`; fotoğraf `Avatar` | `core/settings_view_tests.rs`: `the_accounts_initials_come_from_the_words_of_its_address`, `the_account_description_names_the_user_only_when_it_differs`; `postaci-app/src/lib.rs`: `settings_page::the_account_card_shows_address_and_description` |
| `ShowPassword`, `HasSavedPassword`, `PasswordDescription`, `ForgetPasswordCommand` | `has_saved_password()`, `password_description()`, `forget_password()` | `core/settings_view_tests.rs`: `the_password_row_says_where_it_is_or_that_there_is_none`; `postaci-app/src/lib.rs`: `settings_page::delete_password_shows_only_when_saved` |
| `ErrorMessage`, `InfoMessage` | `SettingsState.error_message`, `info_message`; `show_error()`, `dismiss_error()`, `dismiss_info()`; kayıt hatası `saver_error()` | `core/settings_view_tests.rs`: `the_save_error_is_the_savers`; `postaci-app/src/lib.rs`: `settings_page::the_save_error_bar_shows_only_with_text` |
| `SignedOut`, `SignOutCommand` | `sign_out()` → `SettingsNotice::SignedOut`; kabuk `on_signed_out`, giriş `LoginViewModel::after_sign_out()`; yazma pencereleri `close_for_all()` | `core/settings_view_tests.rs`: `signing_out_forgets_the_password_and_says_so`; `core/login.rs`: `after_signing_out_it_never_connects_by_itself`; `postaci-app/src/compose/window.rs`: `an_unchanged_window_answers_close_all_only_after_its_draft_is_gone`, `a_draft_that_could_not_be_saved_keeps_the_window_for_a_restart_only`; `postaci-app/src/lib.rs`: `shell_sign_out` |
| `AppVersion` | `Settings_VersionFormat` ile `app/settings/about.rs` | `postaci-app/src/lib.rs`: `settings_page::about_shows_the_version` |
| `AccountText.Description()`, `AccountText.NameFromAddress()` | `account_text::description()`, `name_from_address()` (`core/settings_view.rs`) | `core/settings_view_tests.rs`: `the_account_description_names_the_user_only_when_it_differs`, `the_accounts_initials_come_from_the_words_of_its_address` |

### `StartupTaskService.cs` (uygulama; Aşama 7)

| C# üyesi | Rust | Testler |
|---|---|---|
| `GetStateAsync()`, `SetEnabledAsync()` | `Autostart::state()`, `set()` (`app/desktop/autostart.rs`); dosya `desktop_file()` (`core/startup.rs`) | `app/desktop/autostart.rs`: `turning_on_writes_the_file_and_off_removes_it`, `a_folder_that_cannot_be_written_says_why`; `core/startup.rs`: `the_file_starts_postaci_in_the_tray` |

### `StatusKind.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `StatusKind` | `StatusKind` (`core/calendar/format.rs`) | `core/calendar/format.rs`: `a_cancelled_event_is_cancelled_whatever_its_free_busy` |
| `StatusKinds` | `grid::status_class` (`app/calendar/grid.rs`) | `app/calendar/grid.rs`: `every_status_has_a_class` |

### `TrayIcon.cs` (uygulama; Aşama 7)

| C# üyesi | Rust | Testler |
|---|---|---|
| `MenuProvider`, `TrayMenuItem.Separator` | `TrayModel::menu()` → `TrayEntry` (`app/tray.rs`); ksni `PostaciTray` | `app/tray.rs`: `the_menu_offers_mail_only_when_signed_in` |
| `Update()`, `Monochrome` | `tray::update()`; `TrayModel::icon()`, `tooltip()` | `app/tray.rs`: `the_tooltip_counts_unread_mail`, `the_demo_says_so_in_the_tooltip`, `monochrome_uses_the_symbolic_envelope`, `the_symbolic_icons_take_the_panels_color`, `the_symbolic_icons_are_put_where_the_tray_looks` |
| `Dispose()` | `tray::remove()` (çıkışta, yeniden başlatmadan önce) | `examples/desktop_probe.rs`: `the_tray_shows_the_icon`, `the_tray_click_shows_the_window` |

### `UndoOffer.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `UndoOffer` | `struct UndoOffer` (`core/mail/undo.rs`) | `core/mail/actions.rs`: `the_undo_offer_closes_by_itself` |
| `UndoOffer.Lasts` | `UNDO_LASTS` (`core/mail/undo.rs`) | `core/mail/actions.rs`: `the_undo_offer_closes_by_itself` |
| `UndoOffer.Text` | `text` (`core/mail/undo.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone`, `a_delete_can_be_undone` |
| `UndoOffer.IsOpen` | `MailState::undo` (Some/None) (`core/mail/list.rs`) | `core/mail/actions.rs`: `the_undo_offer_closes_by_itself`, `a_move_can_be_undone` |
| `UndoOffer.Offer()` | `offer_undo()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone`, `a_delete_can_be_undone` |
| `UndoOffer.Dismiss` | `dismiss_undo()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `the_undo_offer_closes_by_itself`, `emptying_deleted_items_clears_it_and_ends_undo` |
| `UndoOffer.UndoAsync` | `undo()` (`core/mail/actions.rs`) | `core/mail/actions.rs`: `a_move_can_be_undone`, `a_delete_can_be_undone`, `deleting_in_deleted_items_asks_before_hard_delete` |

### `UserPreferences.cs`

| C# üyesi | Rust | Testler |
|---|---|---|
| `MarkAsReadMode` | `MarkAsReadMode` (`core/preferences.rs`) | `core/mail/main.rs`: `selecting_marks_read_when_mode_is_when_selected`, `never_mode_does_not_mark_read`, `after_delay_marks_read_only_if_still_selected` |
| `AppTheme` | `AppTheme` (`core/preferences.rs`); `app/theme.rs` `is_dark` | `core/settings.rs`: `preferences_round_trip_with_enum_names` |
| `UserPreferences` | `UserPreferences` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults`, `the_defaults_match_the_windows_version`; `core/settings.rs`: `preferences_round_trip_with_enum_names` |
| `UserPreferences.MarkAsReadDelaySeconds` | `mark_as_read_delay_seconds` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.RefreshIntervalSeconds` | `refresh_interval_seconds` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.AlwaysShowRemoteImages` | `always_show_remote_images` (`core/preferences.rs`) | `core/mail/main.rs`: `always_showing_pictures_allows_them_at_once` |
| `UserPreferences.Signature` | `signature` (`core/preferences.rs`) | `core/message_html/dark.rs`: `dark_text_turns_light_and_keeps_its_hue` |
| `UserPreferences.SignatureHtml` | `signature_html` (`core/preferences.rs`); yeni iletide `compose::html::signature_html()` | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.Theme` | `theme` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults`, `the_defaults_match_the_windows_version` |
| `UserPreferences.DarkMessageBodies` | `dark_message_bodies` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.ShowNotifications` | `show_notifications` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.ComposeFontSize` | `compose_font_size` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.MailListPaneWidth` | `mail_list_pane_width` (`core/preferences.rs`); sürükleme `app/mail/columns.rs` | `app/mail/columns.rs`: `column_widths_are_clamped_to_their_limits` |
| `UserPreferences.CalendarSidebarWidth` | `calendar_sidebar_width` (`core/preferences.rs`) — kullanımı `app/calendar/mod.rs` (`SIDEBAR`, `DETAIL`) | `core/preferences.rs`: `missing_preference_fields_take_defaults`; `app/lib.rs`: `the_calendar_columns_have_their_limits` |
| `UserPreferences.CalendarDetailPaneWidth` | `calendar_detail_pane_width` (`core/preferences.rs`) — kullanımı `app/calendar/mod.rs` (`SIDEBAR`, `DETAIL`) | `core/preferences.rs`: `missing_preference_fields_take_defaults`; `app/lib.rs`: `the_calendar_columns_have_their_limits` |
| `UserPreferences.ContactsListPaneWidth` | `contacts_list_pane_width` (`core/preferences.rs`) — Kişiler sayfasının liste sütunu (`app/contacts/page.rs` `LIST`: 400, 320–900) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.QuietStart` | `quiet_start` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.QuietEnd` | `quiet_end` (`core/preferences.rs`) | `core/preferences.rs`: `missing_preference_fields_take_defaults` |
| `UserPreferences.GetSignatureHtml()` | `compose::html::signature_html()` (`core/compose/html.rs`) | `core/compose/html.rs`: `a_legacy_plain_signature_becomes_html`, `the_html_signature_wins`; `core/compose/view_model.rs`: `new_message_starts_with_html_signature_or_converted_legacy_signature` |

## C# testleri

Aynı adlı Rust testi varsa o yazılır; ad değiştiyse en yakın Rust testi; yoksa gerekçe. "Görev 9 kararı" olan konuşma senaryoları Rust'ta parça parça sınanır, C#'taki tek büyük senaryo olarak değil.

### `AccessibleNameTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `Message_row_reads_state_sender_subject_and_flags` | `core/mail/items.rs`: `message_row_reads_state_sender_subject_and_flags` |
| `Read_message_without_flags_reads_only_what_the_row_shows` | `core/mail/items.rs`: `read_message_without_flags_reads_only_what_the_row_shows` |
| `Folder_and_contact_rows_have_names` | `core/mail/folders.rs`: `folder_rows_have_names`; kişi satırları `app/contacts/list.rs` `ContactRow` (`role="option"`, `aria-label`): `postaci-app/src/lib.rs` `contacts_page::letters_head_your_contacts` |

### `AppInfoTests.cs` — yok: Linux'ta önceki sürüm yok — Görev 3 kararı

| C# testi | Rust karşılığı |
|---|---|
| `Settings_of_the_newest_earlier_folder_are_copied_once` | yok: Linux'ta önceki sürüm yok — Görev 3 kararı |
| `Nothing_happens_without_earlier_settings` | yok: Linux'ta önceki sürüm yok — Görev 3 kararı |

### `AppStartupTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `A_start_for_the_tray_never_shows_the_window` | `app/window.rs`: `a_start_for_the_tray_never_shows_the_window`, `a_start_for_the_tray_shows_the_window_when_signing_in_needs_the_user`, `without_a_tray_a_start_for_the_tray_is_minimized` |
| `The_demo_shows_no_Windows_notifications` | değişti (tasarım): demo bildirim gösterir, başlığında "(demo)"; Linux'ta bildirim gönderen süreçle ölür — `core/notifications/content.rs`: `the_demo_says_so_in_the_title`; `core/notifications/center.rs`: `the_demo_says_so` |

### `AttachmentReminderTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Finds_the_words` | `core/compose/reminder.rs`: `finds_the_words` |
| `Ignores_other_words` | `core/compose/reminder.rs`: `ignores_other_words` |
| `The_subject_counts` | `core/compose/reminder.rs`: `the_subject_counts` |
| `The_quoted_original_does_not_count` | `core/compose/reminder.rs`: `the_quoted_original_does_not_count` |
| `The_signature_does_not_count` | `core/compose/reminder.rs`: `the_signature_does_not_count` |
| `Cancel_keeps_the_message` | `core/compose/view_model.rs`: `cancel_keeps_the_message` |
| `Add_attachment_asks_the_window_and_does_not_send` | `core/compose/view_model.rs`: `add_attachment_asks_the_window_and_does_not_send` |
| `Send_anyway_sends` | `core/compose/view_model.rs`: `send_anyway_sends` |
| `Not_asked_with_an_attachment_or_when_turned_off` | `core/compose/view_model.rs`: `not_asked_with_an_attachment_or_when_turned_off` |

### `CalendarContactsTests.cs` — Aşama 4a ve 5 (EWS tarafı Aşama 1, `docs/ews-eslesme.md`)

| C# testi | Rust karşılığı |
|---|---|
| `SetReadState_overwrites_without_change_key_and_suppresses_read_receipts` | `postaci-ews/src/ops/items.rs`: `set_read_state_overwrites_without_change_key_and_suppresses_read_receipts` |
| `FindAppointments_uses_calendar_view_with_time_zone_and_parses_events` | `postaci-ews/src/ops/calendar.rs`: `find_appointments_uses_calendar_view_with_time_zone_and_parses_events` |
| `Mail_requests_do_not_send_time_zone_header` | `postaci-ews/src/ops/items.rs`: `mail_requests_do_not_send_time_zone_header` |
| `CreateAppointment_with_attendees_sends_invitations_in_schema_order` | `postaci-ews/src/ops/calendar.rs`: `create_appointment_with_attendees_sends_invitations_in_schema_order` |
| `CreateAppointment_rejects_end_before_start` | `postaci-ews/src/ops/calendar.rs`: `create_appointment_rejects_end_before_start` |
| `RespondToMeeting_accepts_with_fresh_change_key` | `postaci-ews/src/ops/calendar.rs`: `respond_to_meeting_accepts_with_fresh_change_key` |
| `The_directory_tab_does_not_keep_the_contact_count` | `core/contacts/view_model.rs`: `the_directory_tab_does_not_keep_the_contact_count` |
| `FindContacts_requests_indexed_fields_and_parses_entries` | `postaci-ews/src/ops/contacts.rs`: `find_contacts_requests_indexed_fields_and_parses_entries` |
| `FindContacts_reads_the_smtp_address_kept_beside_an_exchange_internal_one` | `postaci-ews/src/ops/contacts.rs`: `find_contacts_reads_the_smtp_address_kept_beside_an_exchange_internal_one` |
| `FindContacts_looks_up_exchange_internal_addresses_saved_without_smtp` | `postaci-ews/src/ops/contacts.rs`: `find_contacts_looks_up_exchange_internal_addresses_saved_without_smtp` |
| `SearchDirectory_parses_full_contact_data` | `postaci-ews/src/ops/contacts.rs`: `search_directory_parses_full_contact_data` |
| `CreateContact_writes_fields_in_schema_order` | `postaci-ews/src/ops/contacts.rs`: `create_contact_writes_fields_in_schema_order` |

### `CalendarEditingTests.cs` — Aşama 4a (silme) ve 4b (düzenleme)

| C# testi | Rust karşılığı |
|---|---|
| `Editing_the_series_of_an_occurrence_changes_every_occurrence` | `demo/calendar_tests.rs`: `editing_the_series_of_an_occurrence_changes_every_occurrence` |
| `Choosing_the_occurrence_edits_only_that_occurrence` | `demo/calendar_tests.rs`: `choosing_the_occurrence_edits_only_that_occurrence` |
| `Cancelling_the_choice_opens_no_editor_and_deletes_nothing` | silme yarısı: `core/calendar/view_model.rs`: `cancelling_the_scope_question_deletes_nothing`; düzenleyici yarısı `demo/calendar_tests.rs`: `cancelling_the_choice_opens_no_editor_and_deletes_nothing` |
| `Cancelling_a_recurring_meeting_series_removes_every_occurrence` | `core/calendar/view_model.rs`: `cancelling_a_recurring_meeting_series_removes_every_occurrence` |
| `Resizing_an_event_keeps_its_start_and_sets_the_new_end` | `demo/calendar_tests.rs`: `resizing_an_event_keeps_its_start_and_sets_the_new_end` |
| `A_new_series_sends_its_recurrence_from_the_start_date` | `postaci-ews/src/ops/calendar.rs`: `a_new_series_sends_its_recurrence_from_the_start_date` |
| `A_new_weekday_series_shows_its_occurrences_as_one_series` | `demo/calendar_tests.rs`: `a_new_weekday_series_shows_its_occurrences_as_one_series` |
| `Series_master_is_requested_by_occurrence_id` | `postaci-ews/src/ops/calendar.rs`: `series_master_is_requested_by_occurrence_id` |
| `Unchanged_times_are_not_written` | `postaci-ews/src/ops/calendar.rs`: `unchanged_times_are_not_written` |

### `CalendarSyncTests.cs` — Aşama 4a

| C# testi | Rust karşılığı |
|---|---|
| `An_event_added_elsewhere_shows_up_at_the_next_check` | `core/calendar/view_model.rs`: `an_event_added_elsewhere_shows_up_at_the_next_check` |
| `Nothing_is_redrawn_when_nothing_changed` | `core/calendar/view_model.rs`: `nothing_is_redrawn_when_nothing_changed` |
| `The_selected_event_stays_selected_with_its_details_when_another_changes` | `core/calendar/view_model.rs`: `the_selected_event_stays_selected_with_its_details_when_another_changes` |
| `The_details_come_back_when_the_list_dropped_the_selection_while_reloading` | `core/calendar/view_model.rs`: `the_details_come_back_when_the_selected_event_changed` (Linux'ta liste seçimi bırakmaz; seçili etkinlik değişince ayrıntı yeniden okunur) |
| `Changes_wait_while_an_event_is_being_dragged` | `demo/calendar_tests.rs`: `changes_wait_while_an_event_is_being_dragged` |
| `Nothing_is_read_before_the_calendar_was_opened` | `core/calendar/view_model.rs`: `nothing_is_read_before_the_calendar_was_opened` |
| `Only_changes_in_the_calendar_folder_concern_it` | `core/calendar/view_model.rs`: `only_changes_in_the_calendar_folder_concern_it` |

### `ColorMathTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `Contrast_known_pairs` | `core/theme/color_math.rs`: `contrast_known_pairs` |
| `Shades_keep_the_chosen_colors` | WinUI'ye özgü (vurgu tonları); taşınmadı |
| `Shades_are_ordered` | WinUI'ye özgü (vurgu tonları); taşınmadı |
| `Readability_thresholds` | değişti: Linux anahtar çiftleri — `core/theme/color_math.rs`: `readability_thresholds`, `a_transparent_color_is_measured_over_its_background` |
| `Status_colors_get_no_note` | `core/theme/color_math.rs`: `status_colors_get_no_note` |
| `A_status_color_is_moved_only_as_far_as_it_takes_to_read` | WinUI'ye özgü (`ReadableOnPage`); Linux takımları kendi yazı renklerini taşır (Görev 3 kararı) |
| `A_solid_badge_gets_the_text_color_that_reads_best` | WinUI'ye özgü (`TextOn`); Görev 3 kararı |

### `ColorSetEditorTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `Starts_with_the_current_set_and_the_rows_in_key_order` | `core/theme/editor.rs`: `starts_with_the_current_set_and_the_rows_in_key_order` |
| `Choosing_a_set_selects_it_and_stores_the_preference` | `core/theme/editor.rs`: `choosing_a_set_selects_it_and_stores_the_preference` |
| `Changing_a_built_in_selects_its_copy` | `core/theme/editor.rs`: `changing_a_built_in_selects_its_copy` |
| `Editing_the_copy_again_keeps_one_copy` | `core/theme/editor.rs`: `editing_the_copy_again_keeps_one_copy` |
| `The_same_color_changes_nothing` | `core/theme/editor.rs`: `the_same_color_changes_nothing` |
| `Import_error_names_the_key` | `core/theme/editor.rs`: `import_error_names_the_key` |
| `Import_selects_the_new_set_and_clears_the_error` | `core/theme/editor.rs`: `import_selects_the_new_set_and_clears_the_error` |
| `Delete_hidden_for_built_ins_and_returns_to_windows` | değişti: Buzul'a döner — `core/theme/editor.rs`: `delete_hidden_for_built_ins_and_returns_to_buzul` |
| `Export_writes_the_selected_set` | `core/theme/editor.rs`: `export_writes_the_selected_set` |
| `A_failed_save_is_an_error_not_a_crash` | `core/theme/editor.rs`: `a_failed_save_is_an_error_not_a_crash` |
| `Notes_for_checked_keys_only` | `core/theme/editor.rs`: `notes_for_checked_keys_only`, `ratios_are_cut_to_one_decimal` |

### `ColorSetLibraryTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `Built_ins_come_first_then_user_sets_by_name` | `core/theme/library.rs`: `built_ins_come_first_then_user_sets_by_name` |
| `Loads_user_sets_and_skips_broken_ones` | `core/theme/library.rs`: `loads_user_sets_and_skips_broken_ones` |
| `A_missing_folder_is_only_the_built_ins` | `core/theme/library.rs`: `a_missing_folder_is_only_the_built_ins` |
| `Select_unknown_falls_back_to_default` | `core/theme/library.rs`: `select_unknown_falls_back_to_default` |
| `Select_raises_changed_only_on_a_change` | `core/theme/library.rs`: `select_changes_only_on_a_change` |
| `Import_names_clash_with_numbers` | `core/theme/library.rs`: `import_names_clash_with_numbers` |
| `Import_rejects_large_files_and_bad_sets` | `core/theme/library.rs`: `import_rejects_large_files_and_bad_sets` |
| `CleanName_trims_and_limits` | `core/theme/library.rs`: `clean_name_trims_and_limits` |
| `Editing_a_built_in_makes_a_copy` | `core/theme/library.rs`: `editing_a_built_in_makes_a_copy` |
| `Second_copy_is_numbered` | `core/theme/library.rs`: `second_copy_is_numbered` |
| `Editing_a_user_set_saves_it_and_raises_changed` | `core/theme/library.rs`: `editing_a_user_set_saves_it_and_changes_the_current` |
| `Delete_current_returns_to_default` | `core/theme/library.rs`: `delete_current_returns_to_default` |
| `Export_then_import_round_trips` | `core/theme/library.rs`: `export_then_import_round_trips` |
| `File_names_are_safe` | `core/theme/library.rs`: `file_names_are_safe` |

### `ColorSetTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `A_status_kind_follows_free_busy_and_cancellation` | `core/calendar/format.rs`: `a_cancelled_event_is_cancelled_whatever_its_free_busy` |
| `The_default_set_keeps_todays_colors` | değişti: varsayılan Buzul — `core/theme.rs`: `the_built_in_sets_are_buzul_lagun_kehribar_grafit` |
| `New_keys_fall_back_for_older_sets` | `core/theme.rs`: `a_palette_from_windows_with_only_nine_keys_opens` |
| `Accent_is_optional` | `core/theme.rs`: `a_palette_from_windows_with_only_nine_keys_opens` (Görev 10 kararı: `accent: null` Buzul vurgusunu alır) |
| `Accent_on_one_theme_only` | `core/theme/mod.rs`: `accent_on_one_theme_only` |
| `Bad_accent_names_its_key` | `core/theme.rs`: `a_bad_color_names_its_key` |
| `Json_round_trips` | `core/theme/mod.rs`: `json_round_trips` |
| `Built_ins_are_windows_then_postaci_blue` | değişti: Buzul, Lagün, Kehribar, Grafit — `core/theme.rs`: `the_built_in_sets_are_buzul_lagun_kehribar_grafit` |
| `Postaci_blue_values` | değişti (Görev 10 kararı) — `core/theme.rs`: `shared_nine_keys_stay_rrggbb` |
| `Keys_and_get_with` | `core/theme/mod.rs`: `keys_and_get_with` |
| `A_partial_set_takes_the_rest_from_the_default` | `core/theme.rs`: `a_palette_from_windows_with_only_nine_keys_opens` |
| `Unknown_keys_are_ignored` | `core/theme.rs`: `unknown_palette_keys_are_ignored` |
| `A_bad_color_names_its_key` | `core/theme.rs`: `a_bad_color_names_its_key` |
| `A_broken_file_is_a_format_error` | `core/theme.rs`: `a_broken_file_is_an_error` |

### `ComposeWindowStateTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Typed_recipients_subject_or_importance_count_as_changes_to_ask_about` | `core/compose/view_model.rs`: `typed_recipients_subject_or_importance_count_as_changes_to_ask_about` |
| `Saving_the_draft_makes_the_fields_unchanged_again` | `core/compose/view_model.rs`: `saving_the_draft_makes_the_fields_unchanged_again` |
| `The_attachment_area_shows_only_with_something_in_it` | `core/compose/view_model.rs`: `the_attachment_area_shows_only_with_something_in_it` |
| `A_reply_shows_the_area_to_offer_the_originals_files` | `core/compose/view_model.rs`: `a_reply_shows_the_area_to_offer_the_originals_files` |

### `ContactActionsTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `The_actions_ask_for_the_selected_person` | `core/contacts/view_model.rs`: `the_actions_ask_for_the_selected_person` |
| `A_contact_without_an_address_has_no_actions` | `core/contacts/view_model.rs`: `a_contact_without_an_address_has_no_actions`; `postaci-app/src/lib.rs`: `contacts_page::the_toolbar_follows_the_selection` |
| `A_new_message_to_a_person_with_files` | `core/mail/main.rs`: `a_new_message_to_a_person_with_files` |

### `ContactsListTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Your_contacts_go_under_their_first_letters` | `core/contacts/item.rs`: `your_contacts_go_under_their_first_letters`, `turkish_letters_head_their_own_groups_in_alphabet_order`; `core/contacts/view_model.rs`: `your_contacts_load_under_their_letters_with_a_count` |
| `The_directory_is_searched_as_you_type_from_three_letters` | `core/contacts/view_model.rs`: `the_directory_is_searched_as_you_type_from_three_letters` |
| `Your_own_contacts_are_not_searched_as_you_type` | `core/contacts/view_model.rs`: `your_own_contacts_are_not_searched_as_you_type`; `demo/contacts_tests.rs`: `your_own_contacts_are_searched_on_enter` |

### `ContactsPersonTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Someone_in_the_list_is_selected_there` | `core/contacts/view_model.rs`: `someone_in_the_list_is_selected_there` |
| `Someone_else_is_looked_up_in_the_directory` | `core/contacts/view_model.rs`: `someone_else_is_looked_up_in_the_directory` |

### `CurrentColorSetTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `Page_follows_the_current_set` | `postaci-app/src/lib.rs`: `theme_root::page_follows_the_current_set` |

### `DarkMessageTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Dark_scheme_is_offered_only_when_asked` | `core/message_html.rs`: `dark_scheme_is_offered_only_when_asked` |
| `Conversation_headers_have_no_fixed_text_colors` | `core/message_html.rs`: `conversation_headers_have_no_fixed_text_colors` |
| `White_backgrounds_become_the_page` | `core/message_html/dark.rs`: `white_backgrounds_become_the_page` |
| `Dark_text_turns_light_and_keeps_its_hue` | `core/message_html/dark.rs`: `dark_text_turns_light_and_keeps_its_hue` |
| `Colors_that_suit_a_dark_page_are_kept` | `core/message_html/dark.rs`: `colors_that_suit_a_dark_page_are_kept` |
| `Outlook_style_blocks_and_body_link_colors_are_adapted` | `core/message_html/dark.rs`: `outlook_style_blocks_and_body_link_colors_are_adapted` |
| `Images_urls_and_text_are_never_changed` | `core/message_html/dark.rs`: `images_urls_and_text_are_never_changed` |
| `Messages_with_their_own_dark_variant_are_left_alone` | `core/message_html/dark.rs`: `messages_with_their_own_dark_variant_are_left_alone` |
| `Transparency_is_kept` | `core/message_html/dark.rs`: `transparency_is_kept` |
| `Only_the_dark_scheme_adapts_colors` | `core/message_html.rs`: `only_the_dark_scheme_adapts_colors` |
| `Dark_messages_are_on_by_default` | `core/preferences.rs`: `the_defaults_match_the_windows_version` |

### `DeleteUndoTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `Deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected` | `core/contacts/view_model.rs`: `deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected`; `demo/contacts_tests.rs`: `deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected` |
| `Deleting_an_own_event_asks_nothing_and_undo_puts_it_back` | `demo/calendar_tests.rs`: `deleting_an_own_event_asks_nothing_and_undo_puts_it_back` |
| `Cancelling_a_meeting_still_asks_with_the_action_on_the_button_and_offers_no_undo` | `demo/calendar_tests.rs`: `cancelling_a_meeting_still_asks_with_the_action_on_the_button_and_offers_no_undo` |
| `Moving_a_meeting_asks_with_send_update_on_the_button` | `demo/calendar_tests.rs`: `moving_a_meeting_asks_with_send_update_on_the_button` |
| `Moving_to_a_distinguished_folder_names_it_and_returns_the_new_id` | `postaci-ews/src/ops/items.rs`: `moving_to_a_distinguished_folder_names_it_and_returns_the_new_id` |

### `DemoArrivalTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Arriving_mail_is_reported_on_the_streaming_connection` | `postaci-demo/src/transport.rs`: `arriving_mail_is_reported_on_the_streaming_connection` |
| `Only_the_last_arrivals_stay` | `postaci-demo/src/transport.rs`: `only_the_last_arrivals_stay` |

### `DemoMailboxTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `The_working_week_lies_in_the_week_the_calendar_shows` | `demo/transport.rs`: `the_working_week_lies_in_the_week_the_calendar_shows` |
| `Folder_tree_has_the_well_known_folders_first` | `postaci-demo/src/transport.rs`: `folder_tree_has_the_well_known_folders_first` |
| `Conversations_bring_replies_from_other_folders` | `postaci-demo/src/transport.rs`: `conversations_bring_replies_from_other_folders` |
| `Messages_can_be_read_and_marked` | `postaci-demo/src/transport.rs`: `messages_can_be_read_and_marked` |
| `Calendar_week_contact_list_and_directory_are_filled` | takvim yarısı: `demo/transport.rs`: `the_calendar_week_is_filled`; kişiler yarısı `demo/contacts_tests.rs`: `the_contact_list_and_directory_are_filled` |
| `A_forward_draft_keeps_the_original_and_its_files` | `postaci-demo/src/transport.rs`: `a_forward_draft_keeps_the_original_and_its_files` |

### `DesignGuidelineTests.cs` — XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`)

| C# testi | Rust karşılığı |
|---|---|
| `No_text_is_smaller_than_the_caption_size` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `Corners_are_four_or_eight` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_title_bar_fades_while_another_window_is_active` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `F6_and_shift_F6_move_between_the_panes_of_every_page` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_apps_own_animations_follow_windows_animation_effects` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `High_contrast_themes_get_system_colors_for_search_marks_and_caption_buttons` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `Confirmations_name_their_action_and_cancel_never_yes_or_no` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `Mail_contacts_and_calendar_show_the_same_undo_bar` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_count_strip_is_gone_while_there_is_no_count` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_weeks_all_day_row_is_labelled` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `Every_dialog_with_choices_has_a_cancel_button` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `A_closed_undo_bar_leaves_no_gap_under_the_count_strips` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `Ended_and_cancelled_events_fade_in_the_month_agenda_as_in_the_week_view` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_month_view_names_weekdays_as_the_week_view_does_on_the_cards_own_background` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_all_day_label_fits_on_one_line_in_the_time_column` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_reading_pane_placeholder_has_the_empty_lists_round_icon_tile` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `The_agenda_marks_the_selected_event_without_a_bar_beside_its_color_bar` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |
| `Every_app_icon_size_windows_asks_for_is_there` | XAML'e özgü (XAML kaynak dosyalarını denetler; Rust'ta renkler palet anahtarlarından, `theme.rs` `css_variables_name_every_key`) |

### `DesignTests.cs` — XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi)

| C# testi | Rust karşılığı |
|---|---|
| `A_person_keeps_one_initials_color_whatever_the_case` | `core/format/avatar.rs`: `a_person_keeps_one_initials_color_whatever_the_case` |
| `Files_get_a_colored_tag_only_for_office_and_pdf` | `core/format/file_kind.rs`: `files_get_a_colored_tag_only_for_office_and_pdf` |
| `An_attached_message_is_an_item_whatever_its_name` | `core/format/file_kind.rs`: `an_attached_message_is_an_item_whatever_its_name` |
| `Department_and_company_share_one_line` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `The_reading_pane_date_is_short_and_names_the_year_only_when_another` | `core/format/mail_format.rs`: `the_reading_pane_date_is_short_and_names_the_year_only_when_another` |
| `Attendees_are_marked_by_their_answer` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `Your_answer_is_a_pill_except_as_organizer` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `The_account_card_names_the_user_name_only_when_it_is_not_the_address` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `The_contact_list_says_who_someone_is_and_falls_back_to_the_address` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `A_phone_number_links_to_its_digits` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `Ended_events_are_faded_less_than_cancelled_ones` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `The_small_month_marks_every_day_an_event_covers` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `A_week_block_shows_only_the_start` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `A_conversation_row_takes_its_newest_senders_initials` | `core/mail/items.rs`: `a_conversation_row_takes_its_newest_senders_initials` |
| `A_conversation_title_leaves_out_reply_prefixes` | `core/format/mail_format.rs`: `a_conversation_title_leaves_out_reply_prefixes` |
| `Initials_are_the_first_and_last_words_first_letters` | `core/format/avatar.rs`: `initials_are_the_first_and_last_words_first_letters` |
| `Conversation_initials_use_the_apps_light_colors` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `Segmented_choices_tell_screen_readers_which_is_chosen` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `An_opened_conversations_messages_show_without_the_lists_add_animation` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `An_unread_conversations_count_reads_on_its_fill_as_a_color_set_would_make_it` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `An_events_length_reads_in_days_hours_and_minutes` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `A_long_recipient_list_shows_three_names_and_the_count_of_the_rest` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `The_contact_editor_previews_the_initials_the_list_will_show` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `An_availability_row_is_you_a_name_or_the_address` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `A_pill_typed_as_an_address_takes_the_directorys_name` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |
| `The_automatic_reply_card_says_what_the_server_has` | XAML'e özgü (XAML yerleşimi ve stilleri; görünüş `--demo` önizlemesiyle denetlendi) |

### `EmojiChoicesTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Without_recent_emoji_the_box_shows_the_common_ones_in_order` | `core/compose/emoji.rs`: `without_recent_emoji_the_box_shows_the_common_ones_in_order` |
| `The_last_picked_come_first_without_repeats` | `core/compose/emoji.rs`: `the_last_picked_come_first_without_repeats` |
| `A_recent_emoji_no_longer_in_the_box_is_left_out` | `core/compose/emoji.rs`: `a_recent_emoji_no_longer_in_the_box_is_left_out` |
| `Picking_moves_the_emoji_to_the_front_and_keeps_at_most_eight` | `core/compose/emoji.rs`: `picking_moves_the_emoji_to_the_front_and_keeps_at_most_eight` |
| `Recent_emoji_are_kept_with_the_preferences` | `core/compose/emoji.rs`: `recent_emoji_are_kept_with_the_preferences` |

### `EmptyListTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `An_empty_folder_shows_its_own_icon_and_words` | `core/mail/list.rs`: `an_empty_folder_shows_its_own_words` (simge XAML'e özgü) |
| `An_empty_folder_leaves_the_reading_pane_blank` | `core/mail/list.rs`: `an_empty_folder_leaves_the_reading_pane_blank` |
| `A_filter_that_leaves_nothing_says_so_and_can_be_taken_off` | `core/mail/list.rs`: `a_filter_that_leaves_nothing_says_so_and_can_be_taken_off` |

### `EventDetailCardTests.cs` — Aşama 4a

| C# testi | Rust karşılığı |
|---|---|
| `A_plain_appointment_has_no_card` | `core/calendar/entry.rs`: `a_plain_appointment_has_no_card` |
| `A_meeting_shows_its_people_without_lines` | `core/calendar/entry.rs`: `a_meeting_shows_its_people_without_lines` |
| `The_organizer_line_is_left_out_when_you_organize` | `core/calendar/entry.rs`: `the_organizer_line_is_left_out_when_you_organize` |
| `The_organizer_comes_first_once_and_you_are_marked` | `core/calendar/entry.rs`: `the_organizer_comes_first_once_and_you_are_marked` |
| `Your_own_meeting_says_you_organize_it_and_offers_no_answers` | `core/calendar/entry.rs`: `your_own_meeting_says_you_organize_it_and_offers_no_answers` |
| `Whether_the_time_is_free_shows_only_while_your_answer_is_awaited` | `core/calendar/entry.rs`: `whether_the_time_is_free_shows_only_while_your_answer_is_awaited` |
| `Files_alone_make_a_card_without_a_line_above_them` | `core/calendar/entry.rs`: `files_alone_make_a_card_without_a_line_above_them` |
| `A_line_divides_the_people_from_the_files` | `core/calendar/entry.rs`: `a_line_divides_the_people_from_the_files` |

### `EwsClientTests.cs` — Aşama 1 — `docs/ews-eslesme.md`

| C# testi | Rust karşılığı |
|---|---|
| `GetFolderTree_builds_hierarchy_and_orders_well_known_folders_first` | `postaci-ews/src/ops/folders.rs`: `get_folder_tree_builds_hierarchy_and_orders_well_known_folders_first` |
| `FindItems_parses_summaries_and_paging_and_puts_query_after_parent_folder` | `postaci-ews/src/ops/items.rs`: `find_items_parses_summaries_and_paging_and_puts_query_after_parent_folder` |
| `GetItem_parses_recipients_body_and_attachments` | `postaci-ews/src/ops/items.rs`: `get_item_parses_recipients_body_and_attachments` |
| `Send_new_message_without_attachments_is_a_single_CreateItem_with_schema_order` | `postaci-ews/src/ops/send.rs`: `send_new_message_without_attachments_is_a_single_create_item_with_schema_order` |
| `Send_reply_with_attachment_creates_draft_sets_recipients_attaches_and_sends_with_latest_change_key` | `postaci-ews/src/ops/send.rs`: `send_reply_with_attachment_creates_draft_sets_recipients_attaches_and_sends_with_latest_change_key` |
| `Error_response_class_becomes_EwsException_with_code` | Aşama 1 — `docs/ews-eslesme.md` |
| `Unauthorized_becomes_EwsAuthenticationException` | Aşama 1 — `docs/ews-eslesme.md` |
| `Server_busy_fault_is_retried` | `postaci-ews/src/client.rs`: `server_busy_fault_is_retried` |
| `ResolveNames_without_results_returns_empty` | `postaci-ews/src/ops/items.rs`: `resolve_names_without_results_returns_empty` |
| `ResolveNames_returns_multiple_matches_from_warning` | `postaci-ews/src/ops/items.rs`: `resolve_names_returns_multiple_matches_from_warning` |
| `GetAttachment_returns_item_attachment_as_eml` | `postaci-ews/src/ops/items.rs`: `get_attachment_returns_item_attachment_as_eml` |

### `FeatureTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `Saving_an_existing_draft_overwrites_it_and_removes_attachments` | `postaci-ews/src/ops/send.rs`: `saving_an_existing_draft_overwrites_it_and_removes_attachments` |
| `Sending_an_existing_draft_does_not_create_a_new_item` | `postaci-ews/src/ops/send.rs`: `sending_an_existing_draft_does_not_create_a_new_item` |
| `Compose_saves_once_then_updates_the_same_draft` | `core/compose/view_model.rs`: `compose_saves_once_then_updates_the_same_draft` |
| `Saving_a_reply_loads_the_quoted_original_into_the_editor` | `core/compose/view_model.rs`: `saving_a_reply_loads_the_quoted_original_into_the_editor` |
| `Editing_a_draft_prefills_fields_and_existing_attachments` | `core/compose/view_model.rs`: `editing_a_draft_prefills_fields_and_existing_attachments` |
| `Cc_and_Bcc_rows_show_when_chosen_or_filled` | `core/compose/view_model.rs`: `cc_and_bcc_rows_show_when_chosen_or_filled` |
| `Pasted_pictures_become_inline_attachments` | `core/compose/html.rs`: `pasted_pictures_become_inline_attachments` |
| `A_picture_is_attached_once_and_removed_from_the_draft_with_its_image` | `core/compose/view_model.rs`: `a_picture_is_attached_once_and_removed_from_the_draft_with_its_image` |
| `Auto_reply_settings_are_read_and_written` | `core/auto_reply.rs`: `loading_fills_the_form_as_plain_text`, `save_sends_state_times_html_and_audience`; EWS tarafı Aşama 1 |
| `Scheduled_auto_reply_is_active_only_inside_its_window` | `core/auto_reply.rs`: `no_banner_when_replies_are_off_or_their_time_is_over` |
| `Updating_a_meeting_notifies_attendees_and_keeps_body_unless_changed` | `postaci-ews/src/ops/calendar.rs`: `updating_a_meeting_notifies_attendees_and_keeps_body_unless_changed` |
| `Moving_an_appointment_only_changes_start_and_end` | `postaci-ews/src/ops/calendar.rs`: `moving_an_appointment_only_changes_start_and_end` |
| `Availability_is_requested_in_utc_and_parsed_per_attendee` | `postaci-ews/src/ops/calendar.rs`: `availability_is_requested_in_utc_and_parsed_per_attendee` |
| `Updating_a_contact_sets_and_clears_indexed_fields` | `postaci-ews/src/ops/contacts.rs`: `updating_a_contact_sets_and_clears_indexed_fields` |
| `Html_to_plain_text_keeps_line_structure` | `core/message_html.rs`: `html_to_plain_text_keeps_line_structure` |
| `Extract_body_html_drops_document_wrapper_and_scripts` | `core/message_html.rs`: `extract_body_html_drops_document_wrapper_and_scripts` |

### `FolderPaneTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Marking_a_folder_read_asks_once_without_read_receipts` | `postaci-ews/src/ops/items.rs`: `marking_a_folder_read_asks_once_without_read_receipts` |
| `Mark_all_read_clears_the_count_and_the_rows` | `core/mail/actions.rs`: `marking_a_folder_read_marks_its_rows_and_count` |
| `Only_deleted_items_and_junk_can_be_emptied` | `core/mail/folders.rs`: `a_folder_is_emptied_into_deleted_items_or_for_good` |
| `Subfolders_hide_and_show_and_the_choice_is_kept` | `core/mail/main.rs`: `subfolders_hide_and_show_and_the_choice_is_kept` |
| `A_closed_folder_shows_its_subfolders_unread_mail` | `core/mail/folders.rs`: `a_closed_folder_shows_its_subfolders_unread_mail` |
| `Closing_the_folder_around_the_open_one_opens_it_and_opening_a_hidden_one_shows_it` | `core/mail/main.rs`: `closing_the_folder_around_the_open_one_opens_it_and_opening_a_hidden_one_shows_it` |
| `The_empty_reading_pane_says_what_waits_in_the_folder` | `core/mail/list.rs`: `the_empty_reading_pane_says_what_waits_in_the_folder` |
| `The_outbox_has_an_envelope_with_an_arrow` | XAML'e özgü (Segoe simgesi) |

### `FontSettingsTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `Reading_preferences_set_default_font_and_zoom_in_head` | `core/message_html.rs`: `the_reading_font_and_zoom_apply` |
| `Reading_override_forces_font_on_all_elements_and_defaults_change_nothing` | `core/message_html.rs`: `reading_override_forces_font_on_all_elements_and_defaults_change_nothing` |
| `Font_names_cannot_break_out_of_css` | `core/compose/html.rs`: `font_names_cannot_break_out_of_css` |
| `Plain_text_messages_inherit_the_reading_font` | `core/message_html.rs`: `a_plain_text_body_is_shown_as_written` |
| `New_messages_are_wrapped_in_the_compose_font` | `core/compose/view_model.rs`: `new_messages_are_wrapped_in_the_compose_font` |
| `Font_choices_map_default_label_and_flag_restart_for_interface_changes` | `core/settings_view_tests.rs`: `font_choices_map_default_label_and_flag_restart_for_interface_changes` |

### `HelperTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `Autodiscover_prefers_internal_ews_url` | `postaci-ews/src/autodiscover.rs`: `autodiscover_prefers_internal_ews_url` |
| `Autodiscover_reports_address_redirect` | `postaci-ews/src/autodiscover.rs`: `autodiscover_reports_address_redirect` |
| `RecipientParser_handles_names_quotes_and_invalid_tokens` | `core/format/recipients.rs`: `names_quotes_and_invalid_tokens` |
| `RecipientParser_replaces_token_being_typed` | `core/format/recipients.rs`: `replaces_the_token_being_typed` |
| `PrepareForDisplay_injects_csp_into_existing_head` | `core/message_html.rs`: `a_hostile_body_runs_nothing_and_loads_nothing_remote` |
| `PrepareForDisplay_wraps_plain_text_and_allows_remote_when_asked` | `core/message_html.rs`: `a_plain_text_body_is_shown_as_written`; `core/message_html.rs`: `remote_pictures_load_once_allowed` |
| `PlainTextToHtml_encodes_and_keeps_line_breaks` | `core/message_html.rs`: `a_plain_text_body_is_shown_as_written` |
| `ReplaceContentId_substitutes_data_uri` | değişti: cid → `postaci://cid/…` (Görev 10 kararı) — `core/message_html.rs`: `cid_images_are_served_from_the_app_protocol` |
| `ReplyAll_prefill_excludes_own_address_and_prefixes_subject` | `core/compose/view_model.rs`: `reply_all_prefill_excludes_own_address_and_prefixes_subject` |

### `LocalizationTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `Every_language_has_the_same_keys_and_placeholders` | `core/strings/mod.rs`: `every_key_has_turkish_and_english_text`; `core/strings/mod.rs`: `placeholders_match_between_languages` |
| `Keys_used_in_xaml_exist` | XAML'e özgü (Rust'ta metinler `S` sıralamasından; olmayan anahtar derlenmez) |
| `Xaml_has_no_hard_coded_text` | XAML'e özgü (XAML dosyalarını tarar) |
| `Code_has_no_hard_coded_turkish_text` | yok: arayüz metinleri `strings::text(S::…)` ile; tarayan test taşınmadı (Rust'ta `S` dışı metin incelemede aranır) |
| `English_resources_are_embedded` | `core/strings/mod.rs`: `every_key_has_turkish_and_english_text` (kaynaklar `generated.rs` ile ikiliye gömülü) |
| `Language_preference_resolves` | `core/strings/mod.rs`: `language_follows_preference_then_environment`; `core/strings/mod.rs`: `english_follows_a_us_time_locale_and_is_british_otherwise` |
| `Counts_pick_singular_or_plural` | `core/strings/mod.rs`: `a_count_picks_the_one_text_for_one` |
| `Day_and_month_follow_the_culture_order` | `core/format/mail_format.rs`: `day_and_month_follow_the_culture_order` |
| `A_span_of_days_names_a_shared_month_and_year_once` | `core/format/mail_format.rs`: `a_span_of_days_names_a_shared_month_and_year_once` |
| `Changing_the_language_asks_for_a_restart` | `core/settings_view_tests.rs`: `an_unknown_language_is_the_system`; `postaci-app/src/lib.rs`: `settings_page::the_language_restart_bar_shows_after_a_change` |
| `Standard_folders_use_the_interface_language_and_others_keep_the_server_name` | `core/mail/folders.rs`: `standard_folders_use_the_interface_language` |

### `LoginAuthChoiceTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `The_index_follows_the_method` | yok: tek yöntem parola, Windows oturumu yok — Görev 4 kararı |
| `Picking_a_segment_sets_the_method_and_shows_the_password_fields` | yok: Görev 4 kararı |
| `No_selection_leaves_the_method_alone` | yok: Görev 4 kararı |
| `An_empty_user_name_shows_the_address_it_stands_for` | `core/login.rs`: `an_empty_user_name_shows_the_address_it_stands_for` |
| `The_server_address_is_open_only_when_one_was_saved` | `core/login.rs`: `the_server_address_is_open_only_when_one_was_saved` |
| `Connecting_finds_the_server_then_signs_in` | `core/login.rs`: `connect_finds_the_server_with_autodiscover_then_signs_in` |
| `Connecting_can_be_cancelled` | `core/login.rs`: `cancel_stops_connecting_and_unlocks_the_fields` |
| `A_refused_password_is_told_under_the_password` | `core/login.rs`: `a_refused_password_is_shown_under_the_password_field_and_not_retried` |
| `A_missing_password_is_told_under_the_password` | `core/login.rs`: `a_missing_password_is_shown_under_the_password_field` |
| `A_server_not_found_opens_its_address_with_the_error` | `core/login.rs`: `a_server_not_found_opens_its_address_with_the_error` |

### `MailTipsTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Reads_every_tip_for_every_recipient` | `postaci-ews/src/ops/contacts.rs`: `reads_every_tip_for_every_recipient` |
| `Says_what_matters_with_names` | `core/compose/mail_tips.rs`: `says_what_matters_with_names` |
| `Small_lists_and_quiet_recipients_say_nothing` | `core/compose/mail_tips.rs`: `small_lists_and_quiet_recipients_say_nothing` |
| `Size_limit_only_when_exceeded` | `core/compose/mail_tips.rs`: `size_limit_only_when_exceeded` |
| `Problems_come_first_and_the_list_is_capped` | `core/compose/mail_tips.rs`: `problems_come_first_and_the_list_is_capped` |
| `Long_automatic_replies_are_shortened` | `core/compose/mail_tips.rs`: `long_automatic_replies_are_shortened` |
| `Shows_the_warnings_for_the_recipients` | `core/compose/view_model.rs`: `shows_the_warnings_for_the_recipients` |
| `The_same_recipients_are_not_asked_again` | `core/compose/view_model.rs`: `the_same_recipients_are_not_asked_again` |
| `No_recipients_no_warnings_and_errors_stay_quiet` | `core/compose/view_model.rs`: `no_recipients_no_warnings_and_errors_stay_quiet` |

### `MainViewModelTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Background_refresh_prepends_new_mail_and_syncs_read_state` | `core/mail/connection.rs`: `new_mail_arriving_keeps_the_selected_message`; `core/mail/connection.rs`: `mail_read_or_gone_elsewhere_follows_in_the_list` |
| `Started_from_a_notification_the_message_opens_once_the_inbox_is_loaded` | `core/mail/from_notification.rs`: `started_from_a_notification_the_message_opens_once_the_inbox_is_loaded` |
| `A_poll_that_finds_the_list_loading_runs_again_once_it_has_loaded` | `core/mail/connection.rs`: `a_poll_that_finds_the_list_loading_runs_again_once_it_has_loaded` |
| `Selecting_unread_mail_marks_it_read_when_mode_is_WhenSelected` | `core/mail/main.rs`: `selecting_marks_read_when_mode_is_when_selected` |
| `The_read_button_says_what_it_will_do` | `core/mail/list.rs`: `the_read_button_says_what_it_will_do` |
| `Selecting_unread_mail_leaves_it_unread_when_mode_is_Never` | `core/mail/main.rs`: `never_mode_does_not_mark_read` |
| `Delayed_mode_marks_read_only_after_the_delay` | `core/mail/main.rs`: `after_delay_marks_read_only_if_still_selected` |
| `Toggle_read_button_marks_unread_and_reports_no_error` | `core/mail/actions.rs`: `toggle_read_marks_the_selection_read_or_all_read_unread` |
| `Send_receive_checks_for_new_mail_and_reports_failures` | `core/mail/connection.rs`: `send_receive_says_what_went_wrong_and_the_next_check_takes_it_away` |
| `Mark_as_read_on_a_notification_updates_the_row` | `core/mail/from_notification.rs`: `mark_as_read_on_a_notification_updates_the_row` |
| `Delete_on_a_notification_leaves_the_selection_alone` | `core/mail/from_notification.rs`: `delete_on_a_notification_leaves_the_selection_alone` |
| `Several_selected_messages_are_deleted_with_one_request` | `core/mail/actions.rs`: `a_delete_can_be_undone` (iki satır tek `MoveItem`; silme Silinmiş Öğeler'e taşımadır, Görev 8) |
| `Dropped_messages_move_to_the_folder` | `core/mail/actions.rs`: `rows_dropped_on_a_folder_move_there` |
| `Mark_unread_and_mark_read_change_only_the_rows_that_differ` | `core/mail/actions.rs`: `mark_read_and_unread_send_only_the_rows_that_change` |
| `Toggling_a_mixed_selection_marks_everything_read` | `core/mail/actions.rs`: `toggle_read_marks_the_selection_read_or_all_read_unread` |
| `A_poll_takes_out_messages_that_left_the_folder_elsewhere` | `core/mail/connection.rs`: `mail_read_or_gone_elsewhere_follows_in_the_list` |
| `A_poll_keeps_older_rows_that_its_first_page_does_not_reach` | `core/mail/connection.rs`: `a_poll_keeps_older_rows_that_its_first_page_does_not_reach` |
| `The_open_message_stays_on_screen_when_it_left_the_folder_elsewhere` | `core/mail/connection.rs`: `the_open_message_stays_on_screen_when_it_left_the_folder_elsewhere` |
| `Deleting_a_message_already_gone_elsewhere_just_takes_its_row_out` | `core/mail/actions.rs`: `deleting_a_message_already_gone_elsewhere_just_takes_its_row_out` |
| `Marking_a_message_already_gone_elsewhere_read_is_not_an_error` | `core/mail/actions.rs`: `marking_a_message_already_gone_elsewhere_is_not_an_error` |

### `MeetingCancellationTests.cs` — Aşama 4a

| C# testi | Rust karşılığı |
|---|---|
| `While_the_meeting_is_in_the_calendar_the_band_offers_to_remove_it` | `core/calendar/band.rs`: `while_the_meeting_is_in_the_calendar_the_band_offers_to_remove_it` |
| `A_meeting_already_off_the_calendar_shows_as_removed` | `core/calendar/band.rs`: `a_meeting_already_off_the_calendar_shows_as_removed` |
| `An_invitation_still_asks_for_an_answer` | `core/calendar/band.rs`: `an_invitation_still_asks_for_an_answer` |
| `Removing_from_the_calendar_answers_the_cancellation_with_RemoveItem` | `postaci-ews/src/ops/calendar.rs`: `removing_from_the_calendar_answers_the_cancellation_with_remove_item` |
| `A_cancellation_without_the_meetings_times_takes_them_from_its_calendar_item` | `postaci-ews/src/ops/calendar.rs`: `a_cancellation_without_the_meetings_times_takes_them_from_its_calendar_item` |
| `The_demo_cancellation_is_for_a_cancelled_meeting_that_removing_takes_off_the_calendar` | `demo/calendar_tests.rs`: `the_demo_cancellation_is_for_a_cancelled_meeting_that_removing_takes_off_the_calendar` |
| `Opening_a_cancellation_shows_its_band_and_removing_the_meeting_says_so` | `demo/calendar_tests.rs`: `opening_a_cancellation_shows_its_band_and_removing_the_meeting_says_so` |

### `MeetingInvitationTests.cs` — Aşama 4a

| C# testi | Rust karşılığı |
|---|---|
| `The_band_says_when_and_where_the_meeting_is` | `core/calendar/format.rs`: `the_band_says_when_and_where_the_meeting_is` |
| `An_all_day_meeting_says_so_without_a_duration` | `core/calendar/format.rs`: `an_all_day_meeting_says_so_without_a_duration` |
| `The_time_is_free_when_only_the_meeting_itself_and_free_time_are_there` | `core/calendar/format.rs`: `the_time_is_free_when_only_the_meeting_itself_and_free_time_are_there` |
| `A_conflict_names_the_first_event_and_counts_the_rest` | `core/calendar/format.rs`: `a_conflict_names_the_first_event_and_counts_the_rest` |
| `An_answer_given_elsewhere_shows_instead_of_the_buttons_until_changed` | `core/calendar/band.rs`: `an_answer_given_elsewhere_shows_instead_of_the_buttons_until_changed` |
| `Not_answered_yet_shows_the_buttons` | `core/calendar/band.rs`: `not_answered_yet_shows_the_buttons` |
| `The_demo_invitation_is_for_a_meeting_in_the_calendar_and_answering_it_files_it_away` | `demo/calendar_tests.rs`: `the_demo_invitation_is_for_a_meeting_in_the_calendar_and_answering_it_files_it_away` |
| `Opening_an_invitation_shows_its_meeting_with_the_message` | `demo/calendar_tests.rs`: `opening_an_invitation_shows_its_meeting_with_the_message` |

### `MeetingPrepTests.cs` — Aşama 4a

| C# testi | Rust karşılığı |
|---|---|
| `Attendance_counts_without_the_organizer_and_zeros` | `core/calendar/prep.rs`: `attendance_counts_without_the_organizer_and_zeros` |
| `Attendance_as_pills` | `core/calendar/prep.rs`: `attendance_as_pills` |
| `Who_declined_and_who_has_not_answered` | `core/calendar/prep.rs`: `who_declined_and_who_has_not_answered` |
| `Every_kind_has_its_styles_in_App_xaml` | `app/lib.rs`: `every_attendance_kind_has_its_colors` |

### `MeetingReplyTests.cs` — Aşama 4a

| C# testi | Rust karşılığı |
|---|---|
| `A_reply_is_known_by_its_class` | `core/calendar/band.rs`: `a_reply_is_known_by_its_class` |
| `Other_messages_are_no_replies` | `core/calendar/band.rs`: `other_messages_are_no_replies` |
| `The_band_says_who_answered_what_and_offers_nothing_to_do` | `core/calendar/band.rs`: `the_band_says_who_answered_what_and_offers_nothing_to_do` |
| `Tentative_and_declined_answers_read_as_such` | `core/calendar/band.rs`: `tentative_and_declined_answers_read_as_such` |
| `Opening_a_reply_shows_its_band` | `demo/calendar_tests.rs`: `opening_a_reply_shows_its_band` |

### `MessageGroupsTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `A_message_goes_under_its_day` | `core/format/groups.rs`: `a_message_goes_under_its_day` |
| `Earlier_in_the_month_than_last_week_has_its_own_heading` | `core/format/groups.rs`: `earlier_in_the_month_than_last_week_has_its_own_heading` |
| `A_row_names_its_day_only_where_the_heading_does_not` | `core/format/mail_format.rs`: `a_row_names_its_day_only_where_the_heading_does_not` |
| `A_message_opened_under_a_newer_conversation_keeps_its_day` | `core/format/mail_format.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `Rows_fall_under_their_day_in_list_order` | `core/format/groups.rs`: `rows_fall_under_their_day_in_list_order` |
| `A_row_moved_to_the_top_changes_heading_and_an_emptied_heading_goes` | `core/format/groups.rs`: `rows_fall_under_their_day_in_list_order` (yerinde taşıma XAML'e özgü — Görev 2 kararı) |
| `Messages_opened_under_a_conversation_stay_under_its_heading` | `core/mail/items.rs`: `a_message_opened_under_a_newer_conversation_keeps_its_day` |
| `After_midnight_the_headings_are_renamed_in_place` | `core/format/groups.rs`: `after_midnight_the_same_rows_get_new_headings` |
| `Clearing_the_list_clears_the_headings` | `core/format/groups.rs`: `an_empty_list_has_no_headings` |
| `The_inbox_is_listed_under_headings_in_the_same_order` | `core/format/groups.rs`: `rows_fall_under_their_day_in_list_order` |

### `MessageListPolishTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `A_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients` | `core/mail/items.rs`: `a_row_shows_the_senders_photo_but_not_in_folders_that_list_recipients` |
| `Density_and_photos_are_settings_that_start_comfortable_and_on` | `core/preferences.rs`: `the_defaults_match_the_windows_version` |
| `An_empty_list_says_whether_a_search_found_nothing` | `core/mail/list.rs`: `an_empty_list_says_whether_a_search_found_nothing` |
| `Placeholder_rows_show_only_while_an_empty_list_loads` | `core/mail/list.rs`: `placeholder_rows_show_only_while_an_empty_list_loads` |

### `NotificationTextTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Characters_XML_does_not_allow_are_left_out` | `core/notifications/text.rs`: `control_characters_are_left_out` |
| `What_is_allowed_stays_as_it_is` | `core/notifications/text.rs`: `what_is_allowed_stays_as_it_is` |
| `Shortening_never_splits_an_emoji` | `core/notifications/text.rs`: `shortening_never_splits_an_emoji` |
| `Shortening_keeps_a_joined_emoji_whole_or_leaves_it_out` | `core/notifications/text.rs`: `shortening_keeps_a_joined_emoji_whole_or_leaves_it_out` |
| `Short_text_is_not_shortened_and_is_cleaned` | `core/notifications/text.rs`: `short_text_is_not_shortened_and_is_cleaned` |

### `PersonAndForwardTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `Directory_lookup_asks_for_all_properties_by_exact_address` | `postaci-ews/src/ops/contacts.rs`: `directory_lookup_asks_for_all_properties_by_exact_address` |
| `External_addresses_have_no_directory_entry` | `postaci-ews/src/ops/contacts.rs`: `external_addresses_have_no_directory_entry`; `core/contacts/card.rs`: `an_outside_address_says_it_is_not_in_the_directory` |
| `Card_walks_the_manager_chain_to_the_top` | `core/contacts/card.rs`: `card_walks_the_manager_chain_to_the_top` |
| `Card_stops_when_the_directory_loops` | `core/contacts/card.rs`: `card_stops_when_the_directory_loops` |
| `Forward_loads_the_original_with_images_and_attachments_into_the_editor` | `core/compose/view_model.rs`: `forward_loads_the_original_with_images_and_attachments_into_the_editor` |
| `Sender_photos_are_fetched_once_per_address` | `core/session.rs`: `a_photo_is_looked_up_once_per_address` |
| `Folder_list_density_is_a_preference` | `core/preferences.rs`: `the_defaults_match_the_windows_version` |
| `A_second_send_while_the_first_is_preparing_is_ignored` | `core/compose/view_model.rs`: `a_second_send_while_the_first_is_preparing_is_ignored` |
| `A_reply_can_take_the_original_attachments_along` | `core/compose/view_model.rs`: `a_reply_can_take_the_original_attachments_along` |
| `Sending_restores_cid_images_and_the_original_styles` | `core/compose/view_model.rs`: `sending_restores_cid_images_and_the_original_styles` |
| `Discarding_removes_the_automatic_draft_but_a_saved_one_stays` | `core/compose/view_model.rs`: `discarding_removes_the_automatic_draft_but_a_saved_one_stays` |

### `PersonCardTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `The_automatic_reply_comes_from_mail_tips` | `postaci-ews/src/ops/contacts.rs`: `the_automatic_reply_comes_from_mail_tips` |
| `A_distribution_list_expands_to_its_members` | `postaci-ews/src/ops/contacts.rs`: `a_distribution_list_expands_to_its_members` |
| `A_group_card_shows_its_members_instead_of_a_day_or_an_organization` | `core/contacts/card.rs`: `a_group_card_shows_its_members_instead_of_a_day_or_an_organization`; `postaci-app/src/lib.rs`: `person_card::a_list_shows_members_not_a_day` |
| `A_person_card_shows_the_automatic_reply` | `core/contacts/card.rs`: `a_person_card_shows_the_automatic_reply` |
| `Today_reads_as_busy_away_or_free_with_the_time_that_matters` | `core/contacts/card.rs`: `today_reads_as_busy_away_or_free_with_the_time_that_matters` |
| `Today_is_colored_by_what_the_person_is_doing_now` | `core/contacts/card.rs`: `today_is_colored_by_what_the_person_is_doing_now` |

### `QuietHoursTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `A_range_over_midnight` | `core/notifications/quiet.rs`: `a_range_over_midnight` |
| `A_range_within_a_day` | `core/notifications/quiet.rs`: `a_range_within_a_day` |
| `Off_means_never_quiet_by_the_clock` | `core/notifications/quiet.rs`: `off_means_never_quiet_by_the_clock` |
| `The_same_start_and_end_is_no_range` | `core/notifications/quiet.rs`: `the_same_start_and_end_is_no_range` |
| `Weekends` | `core/notifications/quiet.rs`: `weekends` |
| `Meetings` | `core/notifications/quiet.rs`: `meetings` |
| `Broken_times_mean_no_range` | `core/notifications/quiet.rs`: `broken_times_mean_no_range` |
| `The_calendar_is_asked_only_when_it_matters` | `core/notifications/quiet.rs`: `the_calendar_is_asked_only_when_it_matters` |
| `While_quiet_only_high_importance_mail_is_shown_when_allowed` | `core/notifications/quiet.rs`: `while_quiet_only_high_importance_mail_is_shown_when_allowed` |
| `Defaults` | `core/notifications/quiet.rs`: `defaults` |
| `Busy_or_away_now_counts` | `core/notifications/quiet.rs`: `busy_or_away_now_counts` |

### `ReadingCacheTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `A_message_read_before_shows_again_without_asking_the_server` | `core/mail/main.rs`: `a_message_read_before_shows_again_without_asking_the_server` |
| `The_message_below_is_read_ahead_and_opens_without_a_wait` | `core/mail/main.rs`: `the_message_below_is_read_ahead_and_opens_without_a_wait` |
| `The_message_above_is_read_ahead_too` | `core/mail/main.rs`: `the_message_above_is_read_ahead_too` |
| `Reading_ahead_does_not_mark_the_message_read` | `core/mail/main.rs`: `reading_ahead_does_not_mark_the_message_read` |
| `A_message_opened_again_takes_the_read_state_it_has_now` | `core/mail/main.rs`: `a_message_opened_again_takes_the_read_state_it_has_now` |
| `The_cache_keeps_the_messages_used_last` | `core/mail/cache.rs`: `the_cache_keeps_the_messages_used_last` |
| `The_cache_stays_under_its_size_counting_inline_pictures` | `core/mail/cache.rs`: `the_cache_stays_under_its_size_counting_inline_pictures` |
| `A_message_larger_than_the_whole_cache_is_not_kept` | `core/mail/cache.rs`: `a_message_larger_than_the_whole_cache_is_not_kept` |
| `A_kept_message_moves_to_its_new_key_and_conversations_take_the_new_read_state` | `core/mail/cache.rs`: `a_kept_message_moves_to_its_new_key_and_conversations_take_the_new_read_state` |

### `ReadingPaneTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `The_newest_and_unread_messages_are_open_the_older_folded` | `core/message_html.rs`: `the_newest_and_unread_messages_are_open_the_older_folded` |
| `A_header_has_the_short_date_with_the_full_one_on_hover_and_the_recipients_joined` | `core/message_html.rs`: `a_header_has_the_short_date_with_the_full_one_on_hover_and_the_recipients_joined` |
| `Expanding_a_conversation_keeps_its_loaded_pictures` | yok: resimler protokolden gelir, ayrıca yüklenmez — Görev 10 kararı |
| `Several_attachments_are_counted_and_summed` | `core/mail/items.rs`: `several_attachments_are_counted_and_summed` |
| `A_printout_starts_with_the_header_that_the_screen_hides` | `core/message_html.rs`: `a_printout_starts_with_the_header`; `core/mail/items.rs`: `the_body_starts_with_a_header_only_printing_shows` ; yazdırma: `app/mail/print.rs`: `the_printout_is_the_body_with_its_header_and_no_app_chrome`; `app/mail/mod.rs`: `print_is_offered_for_an_open_message` |

### `RecipientTokenTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Text_becomes_pills_and_back` | `core/compose/recipients.rs`: `text_becomes_pills_and_back` |
| `A_typed_word_that_is_no_address_stays_text` | `core/compose/recipients.rs`: `a_typed_word_that_is_no_address_stays_text` |
| `Typed_text_becomes_a_pill_only_as_an_address` | `core/compose/recipients.rs`: `typed_text_becomes_a_pill_only_as_an_address` |
| `Warnings_mark_their_pills` | `core/compose/recipients.rs`: `warnings_mark_their_pills` |
| `Same_addresses_ignore_order_names_and_case` | `core/compose/recipients.rs`: `same_addresses_ignore_order_names_and_case` |

### `ReminderTimingTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `The_reminder_says_how_long_until_the_start` | `core/reminders/timing.rs`: `the_reminder_says_how_long_until_the_start` |
| `A_meeting_ahead_snoozes_until_minutes_before_it_starts` | `core/reminders/timing.rs`: `a_meeting_ahead_snoozes_until_minutes_before_it_starts` |
| `A_meeting_under_way_or_a_task_snoozes_for_a_while` | `core/reminders/timing.rs`: `a_meeting_under_way_or_a_task_snoozes_for_a_while` |
| `An_invitation_is_answered_from_its_notification` | `core/mail/from_notification.rs`: `an_invitation_is_answered_from_its_notification`; `core/notifications/content.rs`: `an_invitation_says_when_and_where_and_offers_answers`; `core/notifications/center.rs`: `an_invitation_notice_answers_the_meeting` |

### `RemindersTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Known_meeting_services_and_jitsi_are_recognized` | `core/calendar/link.rs`: `known_meeting_services_and_jitsi_are_recognized` |
| `Only_meeting_services_count_and_the_organizations_own_hosts_can_be_added` | `core/calendar/link.rs`: `only_meeting_services_count_and_the_organizations_own_hosts_can_be_added` |
| `Meeting_addresses_without_a_scheme_are_recognized` | `core/calendar/link.rs`: `meeting_addresses_without_a_scheme_are_recognized` |
| `Exchanges_join_address_comes_first_then_the_location` | `core/calendar/link.rs`: `exchanges_join_address_comes_first_then_the_location` |
| `Reminders_are_read_and_snoozed_in_exchange` | `postaci-ews/src/ops/reminders.rs`: `reminders_are_read_and_snoozed_in_exchange` |
| `Due_reminders_are_reported_once_with_their_meeting_and_come_back_after_snoozing` | `core/reminders/watcher.rs`: `due_reminders_are_reported_once_with_their_meeting_and_come_back_after_snoozing`; `demo/reminders_tests.rs`: `the_demo_has_a_meeting_whose_reminder_is_due_soon` |
| `A_reminder_is_shown_once_even_when_exchange_moves_its_time_and_not_again_after_dismissing` | `core/reminders/watcher.rs`: `a_reminder_is_shown_once_even_when_exchange_moves_its_time_and_not_again_after_dismissing`; `demo/reminders_tests.rs`: `the_demo_has_a_meeting_whose_reminder_is_due_soon` |
| `The_calendar_offers_to_join_the_meeting_of_the_selected_event` | `core/calendar/view_model.rs`: `the_calendar_offers_to_join_the_meeting_of_the_selected_event` |

### `SearchAndMoveTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Filters_are_added_to_the_words_searched_for` | `core/mail/search.rs`: `filters_are_added_to_the_words_searched_for` |
| `Only_plain_words_are_marked` | `core/mail/search.rs`: `only_plain_words_are_marked` |
| `Words_are_marked_where_a_word_starts` | `core/mail/search.rs`: `words_are_marked_where_a_word_starts` |
| `A_search_in_several_folders_is_merged_newest_first` | `core/mail/search.rs`: `a_search_in_several_folders_is_merged_newest_first` |
| `Move_offers_the_folders_mail_can_go_to` | `core/mail/move_targets.rs`: `move_offers_the_folders_mail_can_go_to` |
| `Quick_filters_narrow_the_list_and_the_title_says_so` | `core/mail/search.rs`: `quick_filters_narrow_the_list_and_the_title_says_so` |
| `A_search_in_all_folders_shows_where_each_result_is` | `core/mail/search.rs`: `a_search_in_all_folders_shows_where_each_result_is` |
| `A_move_can_be_undone` | `core/mail/actions.rs`: `a_move_can_be_undone` |
| `A_delete_can_be_undone` | `core/mail/actions.rs`: `a_delete_can_be_undone` |

### `SettingsPolishTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `The_searched_words_are_marked_in_a_result_even_without_turkish_letters` | `core/settings_page/tests.rs`: `the_searched_words_are_marked_in_a_result_even_without_turkish_letters` |
| `Closed_cards_show_what_is_chosen` | `core/settings_view_tests.rs`: `closed_cards_show_what_is_chosen`; `postaci-app/src/lib.rs`: `settings_page::a_closed_expander_shows_its_value` |
| `Quiet_hours_show_off_or_their_range` | `core/settings_view_tests.rs`: `quiet_hours_show_off_or_their_range` |
| `The_signature_is_saved_only_when_it_changed` | `core/settings_view_tests.rs`: `the_signature_is_saved_only_when_it_changed` |
| `The_password_row_says_where_it_is_or_that_there_is_none` | `core/settings_view_tests.rs`: `the_password_row_says_where_it_is_or_that_there_is_none` |
| `The_accounts_initials_come_from_the_words_of_its_address` | `core/settings_view_tests.rs`: `the_accounts_initials_come_from_the_words_of_its_address` |
| `The_auto_reply_switch_does_not_repeat_on_or_off` | `core/auto_reply.rs`: `the_auto_reply_switch_does_not_repeat_on_or_off` |

### `SettingsSearchTests.cs` — tamam

| C# testi | Rust karşılığı |
|---|---|
| `Matches_regardless_of_case_and_turkish_letters` | `core/settings_page/tests.rs`: `matches_regardless_of_case_and_turkish_letters` |
| `A_match_in_the_description_counts` | `core/settings_page/tests.rs`: `a_match_in_the_description_counts` |
| `Every_word_must_appear` | `core/settings_page/tests.rs`: `every_word_must_appear` |
| `An_empty_query_matches_nothing` | `core/settings_page/tests.rs`: `an_empty_query_matches_nothing` |
| `Missing_texts_are_skipped` | `core/settings_page/tests.rs`: `missing_texts_are_skipped` |
| `Fold_maps_turkish_letters` | `core/settings_page/tests.rs`: `fold_maps_turkish_letters` |

### `SpeedAndConnectionTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `A_read_is_sent_again_after_a_dropped_connection` | `postaci-ews/src/client.rs`: `a_read_is_sent_again_after_a_dropped_connection` |
| `A_change_is_never_sent_twice_and_a_lost_connection_is_reported` | `postaci-ews/src/client.rs`: `a_change_is_never_sent_twice_and_a_lost_connection_is_reported` |
| `A_server_error_is_not_a_lost_connection` | `postaci-ews/src/client.rs`: `a_server_error_is_not_a_lost_connection` |
| `A_read_gives_up_after_its_short_time_limit_but_a_change_waits_longer` | `postaci-ews/src/client.rs`: `a_read_gives_up_after_its_short_time_limit_but_a_change_waits_longer` |
| `Cancelling_is_not_a_time_out` | `postaci-ews/src/client.rs`: `cancelling_is_not_a_time_out` |
| `At_start_up_the_folders_and_the_inbox_are_asked_for_at_once` | yok: Görev 9 kararı — son açılan klasörlerin tutulan listeleri ve açılışta klasörlerle birlikte istenen gelen kutusu (StartInbox) taşınmadı; yalnız hız |
| `The_inbox_asked_for_at_start_up_is_used_once` | yok: Görev 9 kararı — son açılan klasörlerin tutulan listeleri ve açılışta klasörlerle birlikte istenen gelen kutusu (StartInbox) taşınmadı; yalnız hız |
| `Opening_a_message_marks_it_read_while_reading_it` | `core/mail/main.rs`: `selecting_marks_read_when_mode_is_when_selected` |
| `A_folder_opened_again_shows_its_list_at_once_then_brings_it_up_to_date` | yok: Görev 9 kararı — son açılan klasörlerin tutulan listeleri ve açılışta klasörlerle birlikte istenen gelen kutusu (StartInbox) taşınmadı; yalnız hız |
| `A_conversation_list_is_kept_too_and_a_search_is_not` | yok: Görev 9 kararı — son açılan klasörlerin tutulan listeleri ve açılışta klasörlerle birlikte istenen gelen kutusu (StartInbox) taşınmadı; yalnız hız |
| `Without_a_connection_a_list_says_so_quietly_and_loads_when_it_is_back` | `core/mail/main.rs`: `the_list_without_a_connection_says_so_quietly`; `core/mail/connection.rs`: `reconnect_loads_the_folders_that_never_loaded` |
| `Without_a_connection_a_kept_list_stays_on_screen` | yok: Görev 9 kararı — son açılan klasörlerin tutulan listeleri ve açılışta klasörlerle birlikte istenen gelen kutusu (StartInbox) taşınmadı; yalnız hız |
| `An_action_that_fails_without_a_connection_still_says_so` | `core/mail/actions.rs`: `an_action_that_fails_without_a_connection_still_says_so` |
| `Starting_without_a_connection_loads_everything_once_it_is_back` | `core/mail/connection.rs`: `reconnect_loads_the_folders_that_never_loaded` |
| `A_connection_cut_off_during_the_secure_handshake_is_a_lost_connection_and_tried_again` | `postaci-ews/src/client.rs`: `a_connection_cut_off_during_the_secure_handshake_is_a_lost_connection_and_tried_again` |
| `An_untrusted_certificate_is_not_a_lost_connection` | `postaci-ews/src/client.rs`: `an_untrusted_certificate_is_not_a_lost_connection` |
| `A_check_cut_off_during_the_secure_handshake_goes_quietly_offline` | `core/mail/connection.rs`: `a_check_cut_off_during_the_secure_handshake_goes_quietly_offline` |
| `A_failed_check_stops_being_reported_once_a_check_gets_through` | `core/mail/connection.rs`: `send_receive_says_what_went_wrong_and_the_next_check_takes_it_away` |
| `An_action_that_failed_is_still_reported_after_a_check_gets_through` | `core/mail/connection.rs`: `send_receive_says_what_went_wrong_and_the_next_check_takes_it_away` (yalnız denetimin kendi hatası kalkar: `check_error`) |
| `The_log_keeps_the_inner_error_that_tells_a_certificate_from_a_cut_off_connection` | değişti: günlük yalnız işlem adı ve hata türünü yazar (gizlilik kuralı); tür ayrımı `postaci-ews/src/client.rs`: `an_untrusted_certificate_is_not_a_lost_connection` |
| `Once_the_password_is_refused_nothing_more_is_sent_so_the_account_is_not_locked` | `postaci-ews/src/client.rs`: `once_the_password_is_refused_nothing_more_is_sent_so_the_account_is_not_locked` |
| `A_password_refused_on_the_streaming_connection_stops_the_other_requests_too` | `postaci-ews/src/ops/streaming.rs`: `a_password_refused_on_the_streaming_connection_stops_the_other_requests_too` |
| `The_streaming_connection_stops_trying_once_the_password_is_refused` | `core/mail/watcher.rs`: `a_refused_password_stops_the_watcher` |
| `Reminders_stop_checking_once_the_password_is_refused` | `core/reminders/watcher.rs`: `reminders_stop_checking_once_the_password_is_refused` |
| `A_refused_password_says_so_and_nothing_asks_the_server_again` | `core/mail/connection.rs`: `a_refused_password_while_connected_stops_everything_and_asks_again` |
| `Waking_up_starts_the_streaming_connection_over_at_once` | `core/mail/watcher.rs`: `waking_connects_again_at_once` |

### `StreamingConversationTests.cs`

| C# testi | Rust karşılığı |
|---|---|
| `Find_conversations_sorts_by_activity_and_reads_counts` | `postaci-ews/src/ops/conversations.rs`: `find_conversations_sorts_by_activity_and_reads_counts` |
| `Conversation_items_follow_schema_order_and_come_newest_first` | `postaci-ews/src/ops/conversations.rs`: `conversation_items_follow_schema_order_and_come_newest_first` |
| `Conversation_view_lists_threads_and_opens_the_whole_conversation` | `core/mail/main.rs`: `conversation_view_lists_threads_and_opens_the_whole_conversation` |
| `Opening_a_conversation_lists_its_messages_under_it` | `core/mail/main.rs`: `opening_a_conversation_lists_its_messages_under_it` |
| `A_conversation_listed_with_its_messages_opens_without_asking` | `core/mail/main.rs`: `a_conversation_listed_with_its_messages_opens_without_asking` |
| `Opening_a_conversation_lists_its_messages_without_their_text` | `core/mail/main.rs`: `opening_a_conversation_lists_its_messages_without_their_text` |
| `A_conversation_opens_at_once_with_stand_ins_until_its_messages_arrive` | `core/mail/main.rs`: `a_conversation_opens_at_once_with_stand_ins_until_its_messages_arrive` |
| `A_conversation_opened_while_its_messages_are_coming_waits_for_them_without_asking_again` | `core/mail/main.rs`: `a_conversation_opened_while_its_messages_are_coming_waits_for_them_without_asking_again` |
| `A_conversation_closed_while_loading_stays_closed` | `core/mail/main.rs`: `a_conversation_closed_while_loading_stays_closed` |
| `A_conversation_closed_and_opened_again_is_not_asked_for_again` | `core/mail/main.rs`: `a_conversation_closed_and_opened_again_is_not_asked_for_again` |
| `A_conversation_just_read_opens_without_asking_again` | `core/mail/main.rs`: `a_conversation_just_read_opens_without_asking_again` |
| `New_mail_is_reported_in_conversation_view_from_the_first_check` | `core/mail/connection.rs`: `new_mail_is_reported_in_conversation_view_from_the_first_check` |
| `A_poll_takes_out_conversations_deleted_elsewhere` | `core/mail/connection.rs`: `a_poll_takes_out_conversations_deleted_elsewhere` |
| `New_conversations_appear_on_top_while_another_is_open` | `core/mail/connection.rs`: `a_new_conversation_comes_in_on_top_and_the_selection_stays` |
| `A_reply_to_the_conversation_being_read_updates_its_row_and_keeps_it_selected` | `core/mail/items.rs`: `updating_a_conversation_keeps_it_open`; `core/mail/connection.rs`: `a_new_conversation_comes_in_on_top_and_the_selection_stays` (Görev 9 kararı: senaryonun bütünü taşınmadı — WinUI satır sırası ve okuma bölmesinin yeniden okunması) |
| `Reading_a_conversation_marked_read_elsewhere_does_not_reload_the_pane` | `core/mail/main.rs`: `a_conversation_just_read_opens_without_asking_again` (Görev 9 kararı: senaryonun bütünü taşınmadı) |
| `A_reply_to_an_opened_conversation_appears_under_it` | `core/mail/items.rs`: `updating_a_conversation_keeps_it_open` (Görev 9 kararı: açık konuşmanın yeniden listelenmesi `merge_conversations` içinde; bütün senaryo taşınmadı) |
| `Copies_of_one_message_are_listed_once_preferring_the_current_folder` | `postaci-ews/src/ops/conversations.rs`: `copies_of_one_message_are_listed_once_preferring_the_current_folder` |
| `Conversation_messages_are_counted_per_message_not_per_copy` | `postaci-ews/src/ops/conversations.rs`: `conversation_messages_are_counted_per_message_not_per_copy` |
| `Subscribes_to_all_folders` | `postaci-ews/src/ops/streaming.rs`: `subscribes_to_all_folders` |
| `Streamed_envelopes_are_reported_until_the_server_closes` | `postaci-ews/src/ops/streaming.rs`: `streamed_envelopes_are_reported_until_the_server_closes` |
| `A_lost_subscription_is_reported` | `postaci-ews/src/ops/streaming.rs`: `a_lost_subscription_is_reported` |
| `Envelopes_are_taken_only_when_complete` | `postaci-ews/src/ops/streaming.rs`: `envelopes_are_taken_only_when_complete` |
| `Watcher_reports_events_and_refreshes_after_an_outage` | `core/mail/watcher.rs`: `changes_arrive_and_a_reconnect_reports_an_empty_batch` |
| `Only_changes_in_mail_folders_trigger_a_refresh` | `core/mail/connection.rs`: `only_mail_changes_call_for_a_check` |

### `ViewModelBehaviourTests.cs` — kısmen

| C# testi | Rust karşılığı |
|---|---|
| `Preferences_round_trip_through_settings_store` | `core/settings.rs`: `preferences_round_trip_with_enum_names` |
| `Settings_changes_are_saved_immediately` | `core/settings_view_tests.rs`: `indexes_write_their_preferences` (her değişiklik `PreferencesSaver`'a gider); `core/settings.rs`: `flush_writes_now` |
| `New_message_starts_with_html_signature_or_converted_legacy_signature` | `core/compose/view_model.rs`: `new_message_starts_with_html_signature_or_converted_legacy_signature` |
| `Week_range_starts_on_culture_first_day` | `core/format/groups.rs`: `a_us_week_starts_on_sunday` |
| `Tray_and_startup_settings_are_applied_and_saved` | `core/settings_view_tests.rs`: `start_at_login_is_applied_through_its_service`; `postaci-app/src/lib.rs`: `settings_page::a_switch_says_on_or_off` |
| `Startup_turned_off_in_Windows_cannot_be_turned_on_here` | değişti: Linux'ta kullanıcının kapatabileceği ayrı bir yer yok; masaüstünün kapattığı dosya (`Hidden=true`, `X-GNOME-Autostart-enabled=false`) kapalı okunur, açmak dosyayı yeniden yazar — `core/startup.rs`: `a_file_turned_off_by_the_desktop_reads_as_off` |
## `96d1e71` sonrası Windows değişiklikleri (Aşama 8)

Windows deposunda `96d1e71`'den sonra gelen içerik commit'leri: `b5bcf5c`, `83adac3`, `1730e37`.

| C# değişikliği ya da testi | Rust karşılığı |
|---|---|
| `b5bcf5c` `ShowCheckError` hatayı günlüğe yazar; `A_check_that_fails_after_waking_is_written_to_the_log` | `core/mail/connection.rs`: `show_check_error` ("Check for new mail: <tür>"), test `a_check_that_fails_is_written_to_the_log` |
| `b5bcf5c` `A_bar_or_line_shown_for_a_text_goes_away_when_the_text_is_cleared` (`FallbackValue`) | **XAML'e özgü**: x:Bind null bağımsız değişkenle işlevi yeniden çağırmıyordu. Çubuklar `Option` ile çizilir, metin silinince Dioxus yeniden çizer; denetim `core/mail/connection.rs`: `send_receive_says_what_went_wrong_and_the_next_check_takes_it_away` |
| `b5bcf5c` `MessageGroups` başlık değişikliği izi; `A_change_of_headings_is_noted_in_the_log_before_it_is_applied_without_any_subject`, `Filling_the_list_page_by_page_is_not_logged` | yok: WinUI'nin liste denetiminin başlık düzenlemesinde uygulamayı hatasız kapatan çöküşü için tanı izi; Linux'ta o denetim yok |
| `83adac3` iz satırında null olabilirlik uyarısı | yok: C# derleyici uyarısı |
| `1730e37` liste saati testleri bilgisayarın saat dilimine göre | yok: Rust testleri saati ve saat dilimini kendisi verir |

## Windows 0.9.2 (1.4.0)

Windows deposunun `4c34cea` ve `50eb377` commit'lerinden taşınanlar.

| C# üyesi ya da testi | Rust karşılığı |
|---|---|
| `DayStrip`, `DayStripBlock`; `The_strip_places_todays_blocks_between_8_and_18`, `The_strip_has_no_mark_before_8_and_is_gone_after_18` | `core/contacts/day_strip.rs`: `the_strip_places_todays_blocks_between_8_and_18`, `the_strip_has_no_mark_before_8_and_is_gone_from_18_on` |
| `PersonCardViewModel.MailFolders`, `ExceptMessageId`, `LooksInContacts` | `CardOptions`, `load_with()` (`core/contacts/card.rs`) |
| `RecentMail`; `The_card_shows_the_last_three_messages_but_not_the_open_one`, `Without_folders_no_messages_are_looked_for` | `core/contacts/card.rs`: `the_last_three_messages_come_from_every_folder_without_the_open_one`, `no_messages_are_looked_for_without_folders_nor_from_yourself`, `the_card_does_not_wait_for_the_messages`; `postaci-demo/src/contacts_tests.rs` |
| `Contact`; `Someone_outside_the_company_is_filled_in_from_your_contacts`, `Someone_added_to_your_contacts_is_known_the_next_time` | `core/contacts/card.rs`: `someone_outside_the_company_is_filled_in_from_your_contacts`; `postaci-demo/src/contacts_tests.rs`: `someone_added_to_your_contacts_is_known_the_next_time` |
| `PersonMailFolders`, `ShowMessagesFromAsync`, `RestoreScope`; testleri | `core/mail/from_person.rs`: hepsi. Windows'tan farkı: Silinmiş Öğeler ve Önemsiz'e bakılmaz, konuşmanın eski iletisi aramayla açılır |
| `SearchQuery.From` | `core/mail/search.rs`: `a_persons_messages_are_searched_by_address` |
| `TimeStatus.IsOver`, `MeetingInvitationViewModel.IsOver` | `core/calendar/format.rs`: `a_time_that_has_passed_is_neither_free_nor_in_conflict`; `core/calendar/band.rs`: `once_the_meeting_has_ended_the_band_says_so_and_can_still_be_answered`; `core/calendar/view_model.rs`: `an_unanswered_meeting_that_has_ended_says_so` |
| `Save_is_ready_when_a_contact_dialog_opens_filled_in` | WinUI'ye özgü hata; burada Kaydet formun durumundan hesaplanır (`core/contacts/form.rs`: `someone_on_a_card_fills_in_a_new_contact`) |

## Bu tabloyu çıkarırken bulunanlar

Tablo çıkarılırken karşılığı olmayan C# senaryoları Rust'a taşındı; üçü kırmızı geldi ve düzeltildi:

- `a_poll_that_finds_the_list_loading_runs_again_once_it_has_loaded` (`core/mail/connection.rs`): liste yüklenirken gelen denetim, liste gelince yeniden çalışmıyordu; yeni posta bir sonraki denetime kalıyordu.
- `new_mail_is_reported_in_conversation_view_from_the_first_check` (`core/mail/connection.rs`): konuşma görünümünde gelen kutusunda ne olduğu bilinmiyordu; açılıştan sonraki ilk yeni posta bildirilmiyordu.
- `mail_brought_back_to_the_inbox_is_not_new_mail` (`core/mail/actions.rs`): taşıma ya da Geri al ile gelen kutusuna dönen posta yeni posta sayılıyordu.

Var olan davranışı sabitleyen, ilk çalıştırmada geçen testler: `a_poll_keeps_older_rows_that_its_first_page_does_not_reach`, `the_open_message_stays_on_screen_when_it_left_the_folder_elsewhere`, `a_check_cut_off_during_the_secure_handshake_goes_quietly_offline`, `a_poll_takes_out_conversations_deleted_elsewhere` (`core/mail/connection.rs`); `deleting_a_message_already_gone_elsewhere_just_takes_its_row_out`, `marking_a_message_already_gone_elsewhere_is_not_an_error`, `an_action_that_fails_without_a_connection_still_says_so` (`core/mail/actions.rs`).
