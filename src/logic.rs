use std::path::PathBuf;
use std::str::FromStr;
use std::str::Split;

use chrono::Datelike;
use chrono::Local;
use chrono::Timelike;
use frankenstein::client_reqwest::Bot;
use frankenstein::input_file::FileUpload;
use frankenstein::input_file::InputFile;
use frankenstein::methods::EditMessageReplyMarkupParams;
use frankenstein::methods::EditMessageTextParams;
use frankenstein::methods::SendDocumentParams;
use frankenstein::methods::SendMessageParams;
use frankenstein::types::ChatMember;
use frankenstein::types::InlineKeyboardButton;
use frankenstein::types::InlineKeyboardMarkup;
use frankenstein::types::MaybeInaccessibleMessage;
use frankenstein::types::Message;
use frankenstein::types::ReplyMarkup;
use frankenstein::types::User;
use frankenstein::updates::Update;
use frankenstein::updates::UpdateContent;
use frankenstein::AsyncTelegramApi;
use mysql::PooledConn;
use rust_xlsxwriter::workbook::Workbook;
use rust_xlsxwriter::Color;
use rust_xlsxwriter::Format;
use rust_xlsxwriter::FormatAlign;
use rust_xlsxwriter::FormatBorder;

use crate::db::Appeal;
use crate::db::Applicant;
use crate::db::CloseAppealModerator;
use crate::db::ClosedAppeal;
use crate::db::RegisteredUser;
use crate::db::UnregisteredUser;

const LOCATIONS: [&'static str; 3] = ["Корпус A", "Корпус Б", "Магазин"];
const MAX_NUM_ATTEMPTS_TO_ENTER: u32 = 3;
const MAX_NUM_CHANNELS: usize = 1;
const STATUS_CLOSED_ID: u32 = 0;
const STATUS_OPENED_ID: u32 = 1;
const STATUS_PROCESSED_ID: u32 = 2;
const STATUS_UNFINISHED_ID: u32 = 3;
const STATUSES: [&'static str; 3] = ["Закрыто", "Открыто", "На доработку"];

pub async fn handle_update(bot: &Bot, conn: &mut PooledConn, update: &Update) {
    if let UpdateContent::MyChatMember(chat_member) = &update.content {
        if let ChatMember::Administrator(admin) = &chat_member.new_chat_member {
            if let Ok(bot_user) = bot.get_me().await {
                if admin.user.id == bot_user.result.id {
                    if crate::db::select_channels(conn).len() < self::MAX_NUM_CHANNELS {
                        crate::db::insert_into_channels(conn, chat_member.chat.id);
                    }
                }
            }
        } else if let ChatMember::Left(left) = &chat_member.new_chat_member {
            if let Ok(bot_user) = bot.get_me().await {
                if left.user.id == bot_user.result.id {
                    crate::db::delete_from_channels_by_chat_id(conn, chat_member.chat.id);
                }
            }
        }  else if let ChatMember::Kicked(left) = &chat_member.new_chat_member {
            if let Ok(bot_user) = bot.get_me().await {
                if left.user.id == bot_user.result.id {
                    crate::db::delete_from_channels_by_chat_id(conn, chat_member.chat.id);
                }
            }
        } else {
            println!("{:.?}", chat_member.new_chat_member);
        }

        return;
    }

    if let Some(telegram_user) = self::user(update) {
        if let Some(user) = crate::db::select_registered_user_by_telegram_id(
            conn,
            telegram_user.id,
        ) {
            self::handle_registered_user(bot, conn, update, &user).await;
        } else {
            if let Some(user) = crate::db::select_unregistered_user_by_telegram_id(
                conn,
                telegram_user.id,
            ) {
                self::handle_unregistered_user(bot, conn, update, &user).await;
            } else {
                if let UpdateContent::Message(msg) = &update.content {
                    if msg.text.as_ref().map(|s| s.as_str()) == Some("/start") {
                        crate::db::insert_into_unregistered_users(conn, telegram_user.id);

                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Введите своё имя, пожалуйста."))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }
                    }
                }
            }
        }
    }
}

fn create_appeal_markup(appeal: &Appeal) -> InlineKeyboardMarkup {
    let rows = vec![
        vec![
            InlineKeyboardButton::builder()
                .callback_data(format!("/appeals/{}/set_status", appeal.id))
                .text(format!("Изменить статус"))
                .build()
        ],
        vec![
            InlineKeyboardButton::builder()
                .callback_data(format!("/appeals/{}/exit", appeal.id))
                .text(format!("В список обращений"))
                .build()
        ],
    ];

    InlineKeyboardMarkup::builder()
        .inline_keyboard(rows)
        .build()
}

fn create_select_appeals_markup(appeals: &[Appeal], page: u32) -> InlineKeyboardMarkup {
    let mut buttons = Vec::with_capacity(2);
    let mut current_page = 0;
    let mut rows = vec![];

    for appeal in appeals.iter().rev() {
        buttons.push(InlineKeyboardButton::builder()
            .callback_data(format!("/appeals/{}", appeal.id))
            .text(format!("Обращение № {}", appeal.id))
            .build()
        );

        if buttons.len() == 2 {
            rows.push(std::mem::take(&mut buttons));
        }

        if rows.len() == 4 {
            if current_page == page {
                break;
            }

            current_page += 1;
            rows.clear();
        }
    }

    if !buttons.is_empty() {
        rows.push(std::mem::take(&mut buttons));
    }

    if page > 0 {
        buttons.push(InlineKeyboardButton::builder()
            .callback_data(format!("/appeals/page/{}", page - 1))
            .text(format!("Назад"))
            .build()
        );
    }

    buttons.push(InlineKeyboardButton::builder()
        .callback_data(format!("/appeals/page/{}", page + 1))
        .text(format!("Далее"))
        .build()
    );

    rows.push(std::mem::take(&mut buttons));

    InlineKeyboardMarkup::builder()
        .inline_keyboard(rows)
        .build()
}

fn format_appeal(
    appeal: &Appeal,
    applicant: Option<&RegisteredUser>,
    closed_appeal: Option<&ClosedAppeal>,
    last_status_moderator: Option<&RegisteredUser>,
) -> String {
    let mut send_text = format!("Обращение № {}: \n", appeal.id);

    if let Some(applicant) = applicant {
        send_text += &format!("\n");
        send_text += &format!("Заявитель: {}", &applicant.name);

        if let Some(cell_phone_number) = &applicant.cell_phone_number {
            send_text += &format!("\n");
            send_text += &format!("Сотовый номер телефона: {}", cell_phone_number);
        }

        if let Some(work_phone_number) = &applicant.work_phone_number {
            send_text += &format!("\n");
            send_text += &format!("Рабочий номер телефона: {}", work_phone_number);
        }
    }

    send_text += &format!("\n");
    send_text += &format!("Описание проблемы: {}", &appeal.problem);
    send_text += &format!("\n");
    send_text += &format!("Локация: {}", self::LOCATIONS[appeal.location as usize]);
    send_text += &format!("\n");
    send_text += &format!("Помещение: {}", appeal.room);
    send_text += &format!("\n");
    send_text += &format!("Статус: {}", self::STATUSES[appeal.status as usize]);

    if let Some(last_status_moderator) = last_status_moderator {
        if appeal.status != self::STATUS_OPENED_ID {
            send_text += &format!(" ({})", last_status_moderator.name);
        }
    }

    send_text += &format!("\n");
    send_text += &format!("Дата подачи: {}", self::format_datetime(&appeal.date));

    if let Some(closed_appeal) = closed_appeal {
        send_text += &format!("\n");
        send_text += &format!("Решение проблемы: {}", &closed_appeal.solution);
        send_text += &format!("\n");
        send_text += &format!("Дата закрытия: {}", self::format_datetime(&closed_appeal.date));
    }

    send_text
}

fn format_datetime(date: &(impl Datelike + Timelike)) -> String {
    format!(
        "{:02}.{:02}.{:04} {:02}:{:02}:{:02}", 
        date.day(),
        date.month(),
        date.year(),
        date.hour(),
        date.minute(),
        date.second(),
    )
}

async fn handle_applicant(
    bot: &Bot, 
    conn: &mut PooledConn, 
    update: &Update, 
    applicant: &Applicant,
    user: &RegisteredUser,
) {
    if applicant.problem.is_none() {
        if let UpdateContent::Message(msg) = &update.content {
            if let Some(msg_text) = &msg.text {
                crate::db::update_applicants_problem(conn, applicant.id, &msg_text);

                let mut buttons = Vec::with_capacity(2);
                let mut rows = vec![];

                for (i, name) in self::LOCATIONS.into_iter().enumerate() {
                    buttons.push(InlineKeyboardButton::builder()
                        .callback_data(format!("/new/location/{}", i))
                        .text(name)
                        .build()
                    );

                    if buttons.len() == 2 {
                        rows.push(std::mem::take(&mut buttons));
                    }
                }

                if !buttons.is_empty() {
                    rows.push(buttons);
                }

                let inline_keyboard_markup = InlineKeyboardMarkup::builder()
                    .inline_keyboard(rows)
                    .build();
                let send_msg_params = SendMessageParams::builder()
                    .chat_id(msg.chat.id)
                    .reply_markup(ReplyMarkup::InlineKeyboardMarkup(inline_keyboard_markup))
                    .text(format!("Выберите локацию."))
                    .build();

                if let Err(e) = bot.send_message(&send_msg_params).await {
                    println!("Can't send message: {}", e);
                }
            }
        }
    } else if applicant.location.is_none() {
        if let UpdateContent::CallbackQuery(query) = &update.content {
            if let Some(Ok(location)) = query.data.as_ref().map(|s| s.replace("/new/location/", "").parse::<u32>()) {
                crate::db::update_applicants_location(conn, applicant.id, location);

                if let Some(MaybeInaccessibleMessage::Message(msg)) = &query.message {
                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .text(format!("Укажите помещение."))
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                }
            }
        }
    } else if applicant.room.is_none() {
        if let UpdateContent::Message(msg) = &update.content {
            if let Some(msg_text) = &msg.text {
                crate::db::update_applicants_room(conn, applicant.id, &msg_text);

                let buttons = vec![
                    InlineKeyboardButton::builder()
                        .callback_data(format!("/new/submit/cancel"))
                        .text("Отменить")
                        .build(),
                    InlineKeyboardButton::builder()
                        .callback_data(format!("/new/submit/ok"))
                        .text("Отправить")
                        .build(),
                ];

                let inline_keyboard_markup = InlineKeyboardMarkup::builder()
                    .inline_keyboard(vec![buttons])
                    .build();

                let mut send_text = format!("Предварительный просмотр обращения: \n");

                send_text += &format!("\n");
                send_text += &format!("Заявитель: {}", &user.name);

                if let Some(cell_phone_number) = &user.cell_phone_number {
                    send_text += &format!("\n");
                    send_text += &format!("Сотовый номер телефона: {}", cell_phone_number);
                }
                if let Some(work_phone_number) = &user.work_phone_number {
                    send_text += &format!("\n");
                    send_text += &format!("Рабочий номер телефона: {}", work_phone_number);
                }
                if let Some(problem) = &applicant.problem {
                    send_text += &format!("\n");
                    send_text += &format!("Описание проблемы: {}", &problem);
                }
                if let Some(location) = applicant.location {
                    send_text += &format!("\n");
                    send_text += &format!("Локация: {}", self::LOCATIONS[location as usize]);
                }

                send_text += &format!("\n");
                send_text += &format!("Помещение: {}", msg_text);

                let send_msg_params = SendMessageParams::builder()
                    .chat_id(msg.chat.id)
                    .reply_markup(ReplyMarkup::InlineKeyboardMarkup(inline_keyboard_markup))
                    .text(send_text)
                    .build();

                if let Err(e) = bot.send_message(&send_msg_params).await {
                    println!("Can't send message: {}", e);
                }
            }
        }
    } else {
        if let UpdateContent::CallbackQuery(query) = &update.content {
            match query.data.as_ref().map(|s| s.as_str()) {
                Some("/new/submit/cancel") => {
                    crate::db::delete_from_applicants_by_user_id(conn, applicant.id);
                },
                Some("/new/submit/ok") => {
                    let date = Local::now();

                    crate::db::insert_into_appeals(
                        conn,
                        applicant.id,
                        &date,
                        applicant.location.unwrap_or_default(),
                        applicant.problem.as_ref().map(|s| s.as_str()).unwrap_or_default(),
                        applicant.room.as_ref().map(|s| s.as_str()).unwrap_or_default(),
                        self::STATUS_OPENED_ID,
                    );

                    let appeal_id = crate::db::select_appeals(conn)
                        .last()
                        .map(|appeal| appeal.id)
                        .unwrap_or(1);

                    crate::db::delete_from_applicants_by_user_id(conn, applicant.id);

                    if let Some(MaybeInaccessibleMessage::Message(msg)) = &query.message {
                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Обращение № {} было отправлено.", appeal_id))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }
                    }

                    // Рассылка в каналы, в которых был добавлен бот
                    if let Some(appeal) = crate::db::select_appeal_by_id(conn, appeal_id) {
                        for channel in crate::db::select_channels(conn).into_iter() {
                            let send_msg_params = SendMessageParams::builder()
                                .chat_id(channel.chat_id)
                                .text(self::format_appeal(&appeal, Some(user), None, None))
                                .build();

                            if let Err(e) = bot.send_message(&send_msg_params).await {
                                println!("Can't send message: {}", e);
                            }
                        }
                    }
                },
                _ => {},
            }
        }
    }
}

async fn handle_close_appeal_moderator(
    bot: &Bot, 
    conn: &mut PooledConn, 
    moderator: &CloseAppealModerator,
    update: &Update, 
    _: &RegisteredUser,
) {
    if let UpdateContent::Message(msg) = &update.content {
        if let Some(msg_text) = &msg.text {
            crate::db::delete_from_close_appeal_moderators_by_user_id(conn, moderator.id);
            crate::db::insert_into_closed_appeals(conn, moderator.appeal, &Local::now(), msg_text);
            crate::db::update_appeals_status(conn, moderator.appeal, self::STATUS_CLOSED_ID);

            if let Some(appeal) = crate::db::select_appeal_by_id(conn, moderator.appeal) {
                let send_msg_params = SendMessageParams::builder()
                    .chat_id(msg.chat.id)
                    .text(format!("Спасибо за ответ!"))
                    .build();

                if let Err(e) = bot.send_message(&send_msg_params).await {
                    println!("Can't send message: {}", e);
                }

                let applicant = crate::db::select_registered_user_by_id(conn, moderator.id);
                let closed_appeal = if appeal.status == self::STATUS_CLOSED_ID {
                    crate::db::select_closed_appeal_by_id(conn, appeal.id)
                } else {
                    None
                };
                let last_status_moderator = if let Some(moderator) = appeal.last_status_moderator {
                    crate::db::select_registered_user_by_id(conn, moderator)
                } else {
                    None
                };
                let send_text = self::format_appeal(
                    &appeal,
                    applicant.as_ref(),
                    closed_appeal.as_ref(),
                    last_status_moderator.as_ref(),
                );

                let edit_message_text_params = EditMessageTextParams::builder()
                    .chat_id(msg.chat.id)
                    .message_id(moderator.last_message_id)
                    .text(send_text)
                    .build();

                if let Err(e) = bot.edit_message_text(&edit_message_text_params).await {
                    println!("Can't edit message text: {}", e);
                }

                let edit_message_reply_markup_params = EditMessageReplyMarkupParams::builder()
                    .chat_id(msg.chat.id)
                    .message_id(moderator.last_message_id)
                    .reply_markup(self::create_appeal_markup(&appeal))
                    .build();

                if let Err(e) = bot.edit_message_reply_markup(&edit_message_reply_markup_params).await {
                    println!("Can't edit message reply markup: {}", e);
                }

                if let Some(applicant) = applicant {
                    for channel in crate::db::select_channels(conn).into_iter() {
                        let send_text = format!(
                            "У обращения № {} был изменен статус на '{}' пользователем '{}'.\n\nРешение проблемы: {}",
                            appeal.id,
                            self::STATUSES[self::STATUS_CLOSED_ID as usize],
                            applicant.name,
                            msg_text,
                        );

                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(channel.chat_id)
                            .text(send_text)
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }
                    }
                }
            }
        }
    }
}

async fn handle_registered_user(
    bot: &Bot, 
    conn: &mut PooledConn, 
    update: &Update, 
    user: &RegisteredUser,
) {
    if let UpdateContent::CallbackQuery(query) = &update.content {
        if let Some(path) = &query.data {
            async fn depth0<'a>(
                bot: &Bot, 
                conn: &mut PooledConn, 
                it: &'a mut Split<'a, char>, 
                msg: &Message, 
                user: &RegisteredUser,
            ) {
                match it.next() {
                    Some("appeals") => {
                        depth1(bot, conn, it, msg, user).await
                    },
                    _ => {},
                }
            }

            async fn depth1<'a>(
                bot: &Bot, 
                conn: &mut PooledConn, 
                it: &'a mut Split<'a, char>, 
                msg: &Message,
                user: &RegisteredUser,
            ) {
                match it.next() {
                    Some("page") => if let Some(page) = it.next().map(|s| s.parse::<u32>().ok()).unwrap_or(None) {
                        let edit_message_text_params = EditMessageTextParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Список поданных обращений"))
                            .message_id(msg.message_id)
                            .build();

                        if let Err(e) = bot.edit_message_text(&edit_message_text_params).await {
                            println!("Can't edit message text: {}", e);
                        }

                        let edit_message_reply_markup_params = EditMessageReplyMarkupParams::builder()
                            .chat_id(msg.chat.id)
                            .message_id(msg.message_id)
                            .reply_markup(self::create_select_appeals_markup(&crate::db::select_appeals(conn), page))
                            .build();

                        if let Err(e) = bot.edit_message_reply_markup(&edit_message_reply_markup_params).await {
                            println!("Can't edit message reply markup: {}", e);
                        }
                    },
                    Some(s) => if let Ok(appeal_id) = s.parse::<u32>() {
                        if let Some(mut appeal) = crate::db::select_appeal_by_id(conn, appeal_id) {
                            depth2(&mut appeal, bot, conn, it, msg, user).await
                        } else {
                            let send_msg_params = SendMessageParams::builder()
                                .chat_id(msg.chat.id)
                                .text(format!("Извините, но данное обращение больше не существует."))
                                .build();

                            if let Err(e) = bot.send_message(&send_msg_params).await {
                                println!("Can't send message: {}", e);
                            }
                        }
                    }
                    None => {

                    },
                }
            }

            async fn depth2<'a>(
                appeal: &mut Appeal,
                bot: &Bot,
                conn: &mut PooledConn,
                it: &'a mut Split<'a, char>,
                msg: &Message,
                user: &RegisteredUser,
            ) {
                match it.next() {
                    Some("exit") => {
                        let edit_message_text_params = EditMessageTextParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Список поданных обращений"))
                            .message_id(msg.message_id)
                            .build();

                        if let Err(e) = bot.edit_message_text(&edit_message_text_params).await {
                            println!("Can't edit message text: {}", e);
                        }

                        let edit_message_reply_markup_params = EditMessageReplyMarkupParams::builder()
                            .chat_id(msg.chat.id)
                            .message_id(msg.message_id)
                            .reply_markup(self::create_select_appeals_markup(&crate::db::select_appeals(conn), 0))
                            .build();

                        if let Err(e) = bot.edit_message_reply_markup(&edit_message_reply_markup_params).await {
                            println!("Can't edit message reply markup: {}", e);
                        }
                    },
                    Some("set_status") => {
                        depth3(appeal, bot, conn, it, msg, user).await;
                    },
                    Some(_) => {

                    },
                    None => {
                        let applicant = crate::db::select_registered_user_by_id(
                            conn,
                            appeal.applicant,
                        );
                        let closed_appeal = if appeal.status == self::STATUS_CLOSED_ID {
                            crate::db::select_closed_appeal_by_id(conn, appeal.id)
                        } else {
                            None
                        };
                        let last_status_moderator = if let Some(moderator) = appeal.last_status_moderator {
                            crate::db::select_registered_user_by_id(conn, moderator)
                        } else {
                            None
                        };
                        let send_text = self::format_appeal(
                            &appeal,
                            applicant.as_ref(),
                            closed_appeal.as_ref(),
                            last_status_moderator.as_ref(),
                        );

                        let edit_message_text_params = EditMessageTextParams::builder()
                            .chat_id(msg.chat.id)
                            .message_id(msg.message_id)
                            .text(send_text)
                            .build();

                        if let Err(e) = bot.edit_message_text(&edit_message_text_params).await {
                            println!("Can't edit message text: {}", e);
                        }

                        let edit_message_reply_markup_params = EditMessageReplyMarkupParams::builder()
                            .chat_id(msg.chat.id)
                            .message_id(msg.message_id)
                            .reply_markup(self::create_appeal_markup(appeal))
                            .build();

                        if let Err(e) = bot.edit_message_reply_markup(&edit_message_reply_markup_params).await {
                            println!("Can't edit message reply markup: {}", e);
                        }
                    },
                }
            }

            async fn depth3<'a>(
                appeal: &mut Appeal,
                bot: &Bot,
                conn: &mut PooledConn,
                it: &'a mut Split<'a, char>,
                msg: &Message,
                user: &RegisteredUser,
            ) {
                let mut notify_channels_about_change = false;
                let mut is_exit = false;

                match it.next().map(|s| s.parse::<u32>().ok()).unwrap_or(None) {
                    Some(self::STATUS_CLOSED_ID) => if appeal.status == self::STATUS_CLOSED_ID {
                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Данное обращение было закрыто."))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }

                        is_exit = true;
                    } else {
                        crate::db::delete_from_applicants_by_user_id(conn, user.id);
                        crate::db::delete_from_close_appeal_moderators_by_user_id(conn, user.id);
                        crate::db::insert_into_close_appeal_moderators(conn, appeal.id, user.id, msg.message_id);

                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Пожалуйста, опишите, как устранили проблему."))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }
                    },
                    Some(self::STATUS_OPENED_ID) => if appeal.status == self::STATUS_OPENED_ID {
                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Данное обращение открыто."))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }

                        is_exit = true;
                    } else {
                        crate::db::delete_from_closed_appeals_by_id(conn, appeal.id);
                        crate::db::update_appeals_last_status_moderator(conn, appeal.id, user.id);
                        crate::db::update_appeals_status(conn, appeal.id, self::STATUS_OPENED_ID);
                        appeal.last_status_moderator = Some(user.id);
                        appeal.status = self::STATUS_OPENED_ID;
                        notify_channels_about_change = true;
                        is_exit = true;
                    },
                    Some(self::STATUS_PROCESSED_ID) => if appeal.status == self::STATUS_PROCESSED_ID {
                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Данное обращение уже в процессе."))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }

                        is_exit = true;
                    } else {
                        crate::db::delete_from_closed_appeals_by_id(conn, appeal.id);
                        crate::db::update_appeals_last_status_moderator(conn, appeal.id, user.id);
                        crate::db::update_appeals_status(conn, appeal.id, self::STATUS_PROCESSED_ID);
                        appeal.last_status_moderator = Some(user.id);
                        appeal.status = self::STATUS_PROCESSED_ID;
                        is_exit = true;
                        notify_channels_about_change = true;
                    },
                    Some(self::STATUS_UNFINISHED_ID) => if appeal.status == self::STATUS_UNFINISHED_ID {
                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Данное обращение на доработке."))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }

                        is_exit = true;
                    } else {
                        crate::db::delete_from_closed_appeals_by_id(conn, appeal.id);
                        crate::db::update_appeals_last_status_moderator(conn, appeal.id, user.id);
                        crate::db::update_appeals_status(conn, appeal.id, self::STATUS_UNFINISHED_ID);
                        appeal.last_status_moderator = Some(user.id);
                        appeal.status = self::STATUS_UNFINISHED_ID;
                        is_exit = true;
                        notify_channels_about_change = true;
                    },
                    Some(_) => {

                    },
                    None => {
                        let mut buttons = Vec::with_capacity(2);
                        let mut rows = vec![];

                        for (i, name) in self::STATUSES.into_iter().enumerate() {
                            buttons.push(InlineKeyboardButton::builder()
                                .callback_data(format!("/appeals/{}/set_status/{}", appeal.id, i))
                                .text(name)
                                .build()
                            );

                            if buttons.len() == 2 {
                                rows.push(std::mem::take(&mut buttons));
                            }
                        }

                        if !buttons.is_empty() {
                            rows.push(buttons);
                        }

                        let inline_keyboard_markup = InlineKeyboardMarkup::builder()
                            .inline_keyboard(rows)
                            .build();
                        let edit_message_reply_markup_params = EditMessageReplyMarkupParams::builder()
                            .chat_id(msg.chat.id)
                            .message_id(msg.message_id)
                            .reply_markup(inline_keyboard_markup)
                            .build();

                        if let Err(e) = bot.edit_message_reply_markup(&edit_message_reply_markup_params).await {
                            println!("Can't edit message reply markup: {}", e);
                        }
                    },
                };

                if is_exit {
                    let applicant = crate::db::select_registered_user_by_id(
                        conn,
                        appeal.applicant,
                    );
                    let closed_appeal = if appeal.status == self::STATUS_CLOSED_ID {
                        crate::db::select_closed_appeal_by_id(conn, appeal.id)
                    } else {
                        None
                    };
                    let last_status_moderator = if let Some(moderator) = appeal.last_status_moderator {
                        crate::db::select_registered_user_by_id(conn, moderator)
                    } else {
                        None
                    };
                    let send_text = self::format_appeal(
                        &appeal,
                        applicant.as_ref(),
                        closed_appeal.as_ref(),
                        last_status_moderator.as_ref(),
                    );

                    let edit_message_text_params = EditMessageTextParams::builder()
                        .chat_id(msg.chat.id)
                        .message_id(msg.message_id)
                        .text(send_text)
                        .build();

                    if let Err(e) = bot.edit_message_text(&edit_message_text_params).await {
                        println!("Can't edit message text: {}", e);
                    }

                    let edit_message_reply_markup_params = EditMessageReplyMarkupParams::builder()
                        .chat_id(msg.chat.id)
                        .message_id(msg.message_id)
                        .reply_markup(self::create_appeal_markup(appeal))
                        .build();

                    if let Err(e) = bot.edit_message_reply_markup(&edit_message_reply_markup_params).await {
                        println!("Can't edit message reply markup: {}", e);
                    }
                }

                if notify_channels_about_change {
                    for channel in crate::db::select_channels(conn).into_iter() {
                        let send_text = format!(
                            "У обращения № {} был изменен статус на '{}' пользователем '{}'.",
                            appeal.id,
                            self::STATUSES[appeal.status as usize],
                            user.name,
                        );

                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(channel.chat_id)
                            .text(send_text)
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }
                    }
                }
            }

            let mut it = path[1..].split('/');

            if let Some(MaybeInaccessibleMessage::Message(msg)) = &query.message {
                depth0(bot, conn, &mut it, msg, user).await;
            }
        }
    } else if let UpdateContent::Message(msg) = &update.content {
        match msg.text.as_ref().map(|s| s.as_str()).unwrap_or("/") {
            "/appeals" => {
                let appeals = crate::db::select_appeals(conn);
                let markup = self::create_select_appeals_markup(&appeals, 0);

                if !appeals.is_empty() {
                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .reply_markup(ReplyMarkup::InlineKeyboardMarkup(markup))
                        .text("Список поданных обращений")
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                } else {
                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .text("Извините, но в базе данных отсутствуют обращения.")
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                }

                return;
            },
            "/new" => {
                crate::db::delete_from_applicants_by_user_id(conn, user.id);
                crate::db::delete_from_close_appeal_moderators_by_user_id(conn, user.id);
                crate::db::insert_into_applicants(conn, user.id);

                let send_msg_params = SendMessageParams::builder()
                    .chat_id(msg.chat.id)
                    .text("Опишите проблему, пожалуйста.")
                    .build();

                if let Err(e) = bot.send_message(&send_msg_params).await {
                    println!("Can't send message: {}", e);
                }

                return;
            },
            "/report" => {
                let mut current_month = 0;
                let mut current_row = 1;
                let mut current_year = 0;
                let mut current_worksheet = None;
                let mut workbook = Workbook::new();

                for appeal in crate::db::select_appeals(conn).into_iter() {
                    const MONTHS: [&'static str; 12] = [
                        "Январь", 
                        "Февраль", 
                        "Март", 
                        "Апрель", 
                        "Май", 
                        "Июнь", 
                        "Июль", 
                        "Август", 
                        "Сентябрь", 
                        "Октябрь", 
                        "Ноябрь", 
                        "Декабрь",
                    ];

                    if current_month != appeal.date.month0() || current_year != appeal.date.year() {
                        let title_format = Format::new()
                            .set_align(FormatAlign::Left)
                            .set_align(FormatAlign::Top)
                            .set_bold()
                            .set_border(FormatBorder::Thin);

                        current_row = 1;
                        current_month = appeal.date.month0();
                        current_year = appeal.date.year();

                        let new_worksheet = workbook.add_worksheet();
                        let worksheet_title = format!("{} {}", MONTHS[current_month as usize], current_year);

                        let _ = new_worksheet.set_column_width(0, 4);
                        let _ = new_worksheet.set_column_width(1, 16);
                        let _ = new_worksheet.set_column_width(2, 32);
                        let _ = new_worksheet.set_column_width(3, 16);
                        let _ = new_worksheet.set_column_width(4, 16);
                        let _ = new_worksheet.set_column_width(5, 12);
                        let _ = new_worksheet.set_column_width(6, 16);
                        let _ = new_worksheet.set_column_width(7, 16);
                        let _ = new_worksheet.set_column_width(8, 32);
                        let _ = new_worksheet.set_name(worksheet_title);
                        let _ = new_worksheet.set_row_height(0, 64);
                        let _ = new_worksheet.write_with_format(0, 0, "№", &title_format);
                        let _ = new_worksheet.write_with_format(0, 1, "Заявитель", &title_format);
                        let _ = new_worksheet.write_with_format(0, 2, "Описание проблемы", &title_format);
                        let _ = new_worksheet.write_with_format(0, 3, "Локация", &title_format);
                        let _ = new_worksheet.write_with_format(0, 4, "Помещение", &title_format);
                        let _ = new_worksheet.write_with_format(0, 5, "Статус", &title_format);
                        let _ = new_worksheet.write_with_format(0, 6, "Дата подачи", &title_format);
                        let _ = new_worksheet.write_with_format(0, 7, "Дата закрытия", &title_format);
                        let _ = new_worksheet.write_with_format(0, 8, "Решение проблемы", &title_format);

                        current_worksheet = Some(new_worksheet);
                    }

                    if let Some(worksheet) = &mut current_worksheet {
                        const COLORS: [u32; 3] = [
                            0xDDE8CB,
                            0xFFB66C,
                            0xFFFFA6,
                        ];

                        let date_format = Format::new()
                            .set_align(FormatAlign::Left)
                            .set_align(FormatAlign::Top)
                            .set_background_color(Color::RGB(COLORS[appeal.status as usize]))
                            .set_border(FormatBorder::Thin)
                            .set_num_format("DD.MM.YYYY HH:MM")
                            .set_text_wrap();
                        let record_format = Format::new()
                            .set_align(FormatAlign::Left)
                            .set_align(FormatAlign::Top)
                            .set_background_color(Color::RGB(COLORS[appeal.status as usize]))
                            .set_border(FormatBorder::Thin)
                            .set_text_wrap();

                        let _ = worksheet.write_with_format(
                            current_row,
                            0,
                            format!("{}", appeal.id),
                            &record_format,
                        );

                        if let Some(user) = crate::db::select_registered_user_by_id(conn, appeal.applicant) {
                            let _ = worksheet.write_with_format(
                                current_row,
                                1,
                                format!("{}", user.name),
                                &record_format,
                            );
                        } else {
                            let _ = worksheet.write_with_format(
                                current_row,
                                1,
                                String::new(),
                                &record_format,
                            );
                        }

                        let _ = worksheet.write_with_format(
                            current_row,
                            2,
                            format!("{}", appeal.problem),
                            &record_format,
                        );
                        let _ = worksheet.write_with_format(
                            current_row,
                            3,
                            format!("{}", self::LOCATIONS[appeal.location as usize]), 
                            &record_format,
                        );
                        let _ = worksheet.write_with_format(
                            current_row,
                            4,
                            format!("{}", appeal.room),
                            &record_format,
                        );
                        let _ = worksheet.write_with_format(
                            current_row,
                            5,
                            format!("{}", self::STATUSES[appeal.status as usize]), 
                            &record_format,
                        );
                        let _ = worksheet.write_with_format(
                            current_row,
                            6,
                            &appeal.date,
                            &date_format,
                        );

                        if let Some(appeal) = crate::db::select_closed_appeal_by_id(conn, appeal.id) {
                            let _ = worksheet.write_with_format(
                                current_row,
                                7,
                                &appeal.date,
                                &date_format,
                            );
                            let _ = worksheet.write_with_format(
                                current_row,
                                8,
                                &appeal.solution,
                                &record_format,
                            );
                        } else {
                            let _ = worksheet.write_with_format(
                                current_row,
                                7,
                                "",
                                &record_format,
                            );
                            let _ = worksheet.write_with_format(
                                current_row,
                                8,
                                "",
                                &record_format,
                            );
                        }

                        current_row += 1;
                    }
                }

                let dir = fastrand::u128(..);

                if let Err(e) = std::fs::create_dir_all(&format!("./cache/{:x}", dir)) {
                    println!("Can't create directory `{}`: {}", format!("./cache/{:x}", dir), e);
                }

                let path = PathBuf::from_str(&format!("./cache/{:x}/report.xlsx", dir)).unwrap();

                if let Err(e) = workbook.save(&path) {
                    println!("Can't save workbook `{}`: {}", format!("./cache/{:x}/report.xlsx", dir), e);
                } else {
                    let send_doc_params = SendDocumentParams::builder()
                        .chat_id(msg.chat.id)
                        .document(FileUpload::InputFile(InputFile::from(path)))
                        .build();

                    if let Err(e) = bot.send_document(&send_doc_params).await {
                        println!("Can't send document: {}", e);
                    }
                }

                return;
            },
            "/show_active" => {
                let appeals = crate::db::select_active_appeals(conn);

                if !appeals.is_empty() {
                    let mut send_text = format!("Список активных обращений:\n\n");

                    for appeal in appeals.into_iter().rev() {
                        send_text += &format!(
                            "Обращение № {} ({})\n",
                            appeal.id,
                            self::STATUSES[appeal.status as usize],
                        );
                    }

                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .text(send_text)
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                } else {
                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .text("Отсутствуют активные обращения🥳")
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                }

                return;
            },
            _ => {},
        }
    }

    if let Some(applicant) = crate::db::select_applicants_by_id(conn, user.id).into_iter().next() {
        self::handle_applicant(bot, conn, update, &applicant, user).await;
        return;
    }

    if let Some(moderator) = crate::db::select_close_appeal_moderator_by_id(conn, user.id).into_iter().next() {
        self::handle_close_appeal_moderator(bot, conn, &moderator, update, user).await;
        return;
    }
}

async fn handle_unregistered_user(
    bot: &Bot,
    conn: &mut PooledConn,
    update: &Update,
    unregistered_user: &UnregisteredUser,
) {
    if unregistered_user.num_attempts_to_enter >= self::MAX_NUM_ATTEMPTS_TO_ENTER {
        if let UpdateContent::Message(msg) = &update.content {
            let send_msg_params = SendMessageParams::builder()
                .chat_id(msg.chat.id)
                .text(format!("Извините, но было предпринято множество попыток войти. Попробуйте, позже."))
                .build();

            if let Err(e) = bot.send_message(&send_msg_params).await {
                println!("Can't send message: {}", e);
            }
        }
    } else if unregistered_user.name.is_none() {
        if let UpdateContent::Message(msg) = &update.content {
            if let Some(msg_text) = &msg.text {
                let registered_users = crate::db::select_registered_users_by_name(conn, &msg_text);

                if !registered_users.is_empty() {
                    crate::db::update_unregistered_users_name(
                        conn,
                        unregistered_user.telegram_id,
                        &msg_text,
                    );

                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .text(format!("Введите свой сотовый номер телефона в формате '89xxxxxxxxx'."))
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                } else {
                    crate::db::update_unregistered_users_num_attempts_to_enter(
                        conn,
                        unregistered_user.telegram_id,
                        unregistered_user.num_attempts_to_enter + 1,
                    );

                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .text(format!(
                            "Извините, но такой пользователь '{}' не был найден в базе данных.", 
                            &msg_text
                        ))
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                }
            }
        }
    } else {
        if let UpdateContent::Message(msg) = &update.content {
            if let Some(msg_text) = &msg.text {
                if let Some(registered_user) = crate::db::select_registered_user_by_cell_phone_number(conn, msg_text) {
                    if unregistered_user.name.as_ref() == Some(&registered_user.name) {
                        crate::db::delete_from_unregistered_users_by_telegram_id(
                            conn, 
                            unregistered_user.telegram_id,
                        );
                        crate::db::update_registered_users_telegram_id(
                            conn, 
                            registered_user.id, 
                            unregistered_user.telegram_id,
                        );

                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!(
                                "Добро пожаловать, {}. Здесь вы можете оставить своё обращение.", 
                                registered_user.name,
                            ))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }
                    } else {
                        let send_msg_params = SendMessageParams::builder()
                            .chat_id(msg.chat.id)
                            .text(format!("Введите номер телефона."))
                            .build();

                        if let Err(e) = bot.send_message(&send_msg_params).await {
                            println!("Can't send message: {}", e);
                        }
                    }
                } else {
                    crate::db::update_unregistered_users_num_attempts_to_enter(
                        conn,
                        unregistered_user.telegram_id,
                        unregistered_user.num_attempts_to_enter + 1,
                    );

                    let send_msg_params = SendMessageParams::builder()
                        .chat_id(msg.chat.id)
                        .text(format!(
                            "Извините, но пользователь с номером телефона '{}' не был найден в базе данных.",
                            msg_text,
                        ))
                        .build();

                    if let Err(e) = bot.send_message(&send_msg_params).await {
                        println!("Can't send message: {}", e);
                    }
                }
            }
        }
    }
}

fn user<'a>(update: &'a Update) -> Option<&'a User> {
    match &update.content {
        UpdateContent::CallbackQuery(query) => Some(&query.from),
        UpdateContent::Message(msg) => msg.from.as_ref().map(|user| user.as_ref()),
        _ => None,
    }
}
