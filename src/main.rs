use frankenstein::client_reqwest::Bot;
use frankenstein::methods::GetUpdatesParams;
use frankenstein::types::AllowedUpdate;
use frankenstein::AsyncTelegramApi;
use mysql::Opts;
use mysql::Pool;

mod db;
mod logic;

#[tokio::main]
async fn main() {
    let mut db_url = None;
    let mut token = None;
    let mut it = std::env::args();

    while let Some(s) = it.next() {
        match s.as_str() {
            "--db" => {
                db_url = it.next()
                    .map(|s| Opts::try_from(format!("mysql://{}", s).as_str())
                    .expect("Incorrect database options"));
            },
            "--token" => {
                token = it.next();
            },
            _ => {},
        }
    }

    // Иницилизиация базы данных
    let pool = Pool::new(db_url.clone().expect("Database URL is none")).expect("Can't create MySQL pool");
    let mut conn = pool.get_conn().expect("Can't create MySQL connection");

    crate::db::create_tables(&mut conn);

    std::mem::drop(conn);
    std::mem::drop(pool);

    // Запуск бота
    let bot = Bot::new(&token.expect("Telegram token is none"));

    let mut get_update_params = GetUpdatesParams::builder()
        .allowed_updates(vec![
            AllowedUpdate::CallbackQuery,
            AllowedUpdate::ChatMember,
            AllowedUpdate::Message,
            AllowedUpdate::MyChatMember,
        ])
        .build();

    loop {
        while let Ok(updates) = bot.get_updates(&get_update_params).await {
            if !updates.ok {
                continue;
            }

            for update in updates.result.iter() {
                let pool = Pool::new(db_url.clone().expect("Database URL is none")).expect("Can't create MySQL pool");

                if let Ok(mut conn) = pool.get_conn() {
                    crate::logic::handle_update(&bot, &mut conn, &update).await;

                    get_update_params.offset = Some(i64::from(update.update_id) + 1);
                }
            }
        }
    }
}
