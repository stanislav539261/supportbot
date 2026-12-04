use chrono::Datelike;
use chrono::NaiveDateTime;
use chrono::Timelike;
use mysql::PooledConn;
use mysql::prelude::FromRow;
use mysql::prelude::Queryable;

#[derive(FromRow)]
pub struct Appeal {
    pub id: u32,
    pub applicant: u32,
    pub date: NaiveDateTime,
    pub location: u32,
    pub problem: String,
    pub room: String,
    pub status: u32,
    pub last_status_moderator: Option<u32>,
}

#[derive(FromRow)]
pub struct Applicant {
    pub id: u32,
    pub location: Option<u32>,
    pub problem: Option<String>,
    pub room: Option<String>,
}

#[derive(FromRow)]
pub struct Channel {
    pub chat_id: i64,
}

#[derive(FromRow)]
pub struct CloseAppealModerator {
    pub id: u32,
    pub appeal: u32,
    pub last_message_id: i32,
}

#[derive(FromRow)]
pub struct ClosedAppeal {
    pub id: u32,
    pub date: NaiveDateTime,
    pub solution: String,
}

#[derive(FromRow)]
pub struct RegisteredUser {
    pub id: u32,
    pub name: String,
    pub cell_phone_number: Option<String>,
    pub work_phone_number: Option<String>,
    pub telegram_id: Option<u64>,
}

#[derive(FromRow)]
pub struct UnregisteredUser {
    pub telegram_id: u64,
    pub name: Option<String>,
    pub num_attempts_to_enter: u32,
}

pub fn create_tables(conn: &mut PooledConn) {
    let create_table_appeals_query = format!(r"
        CREATE TABLE IF NOT EXISTS appeals(
            id INT NOT NULL auto_increment,
            applicant INT NOT NULL,
            date DATETIME NOT NULL,
            problem TEXT NOT NULL,
            location INT NOT NULL,
            room VARCHAR(255) NOT NULL,
            status INT NOT NULL,
            last_status_moderator INT,
            PRIMARY KEY(id)
        );
    ");

    if let Err(e) = conn.query_drop(create_table_appeals_query) {
        println!("Can't create table `appeals`: {}", e)
    }

    let create_table_applicants_query = format!(r"
        CREATE TABLE IF NOT EXISTS applicants(
            id INT NOT NULL,
            location INT,
            problem TEXT,
            room VARCHAR(255),
            PRIMARY KEY(id)
        );
    ");

    if let Err(e) = conn.query_drop(create_table_applicants_query) {
        println!("Can't create table `applicants`: {}", e)
    }

    let create_table_channels_query = format!(r"
        CREATE TABLE IF NOT EXISTS channels(
            chat_id BIGINT NOT NULL,
            PRIMARY KEY(chat_id)
        );
    ");

    if let Err(e) = conn.query_drop(create_table_channels_query) {
        println!("Can't create table `channels`: {}", e)
    }

    let create_table_close_appeal_moderators_query = format!(r"
        CREATE TABLE IF NOT EXISTS close_appeal_moderators(
            id INT NOT NULL,
            appeal INT NOT NULL,
            last_message_id BIGINT NOT NULL,
            PRIMARY KEY(id)
        );
    ");

    if let Err(e) = conn.query_drop(create_table_close_appeal_moderators_query) {
        println!("Can't create table `close_appeal_moderators`: {}", e)
    }

    let create_table_closed_appeals_query = format!(r"
        CREATE TABLE IF NOT EXISTS closed_appeals(
            id INT NOT NULL,
            date DATETIME NOT NULL,
            solution TEXT NOT NULL,
            PRIMARY KEY(id)
        );
    ");

    if let Err(e) = conn.query_drop(create_table_closed_appeals_query) {
        println!("Can't create table `closed_appeals`: {}", e)
    }

    let create_table_registered_users_query = format!(r"
        CREATE TABLE IF NOT EXISTS registered_users(
            id INT NOT NULL auto_increment,
            name VARCHAR(255) NOT NULL,
            cell_phone_number VARCHAR(255),
            work_phone_number VARCHAR(255) NOT NULL,
            telegram_id BIGINT,
            PRIMARY KEY(id)
        );
    ");

    if let Err(e) = conn.query_drop(create_table_registered_users_query) {
        println!("Can't create table `registered_users`: {}", e)
    }

    let create_table_unregistered_users_query = format!(r"
        CREATE TABLE IF NOT EXISTS unregistered_users(
            telegram_id BIGINT NOT NULL,
            name VARCHAR(255),
            num_attempts_to_enter INT NOT NULL DEFAULT 0,
            PRIMARY KEY(telegram_id)
        );
    ");

    if let Err(e) = conn.query_drop(create_table_unregistered_users_query) {
        println!("Can't create table `registered_users`: {}", e)
    }
}

pub fn delete_from_applicants_by_user_id(conn: &mut PooledConn, user_id: u32) {
    let query = format!(
        r"DELETE FROM applicants WHERE id = {};",
        user_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't delete from table `applicants`: {}", e);
    }
}

pub fn delete_from_channels_by_chat_id(conn: &mut PooledConn, chat_id: i64) {
    let query = format!(
        r"DELETE FROM channels WHERE chat_id = {};",
        chat_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't delete from table `channels`: {}", e);
    }
}

pub fn delete_from_close_appeal_moderators_by_user_id(conn: &mut PooledConn, user_id: u32) {
    let query = format!(
        r"DELETE FROM close_appeal_moderators WHERE id = {};",
        user_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't delete from table `close_appeal_moderators`: {}", e);
    }
}

pub fn delete_from_closed_appeals_by_id(conn: &mut PooledConn, id: u32) {
    let query = format!(
        r"DELETE FROM closed_appeals WHERE id = {};",
        id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't delete from table `closed_appeals`: {}", e);
    }
}

pub fn delete_from_unregistered_users_by_telegram_id(conn: &mut PooledConn, telegram_id: u64) {
    let query = format!(
        r"DELETE FROM unregistered_users WHERE telegram_id = {};",
        telegram_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't delete from table `unregistered_users`: {}", e);
    }
}

pub fn insert_into_appeals(
    conn: &mut PooledConn,
    applicant_id: u32,
    date: &(impl Datelike + Timelike),
    location: u32,
    problem: &str,
    room: &str,
    status: u32,
) {
    let query = format!(
        r"INSERT INTO appeals(applicant, date, location, problem, room, status) VALUES({}, {}, {}, '{}', '{}', {})",
        applicant_id,
        format!("STR_TO_DATE('{}','%d-%m-%Y %H:%i:%s')", self::format_datetime(date)),
        location,
        problem,
        room,
        status,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't insert into table `appeals`: {}", e)
    }
}

pub fn insert_into_applicants(conn: &mut PooledConn, user_id: u32) {
    let query = format!(
        r"INSERT INTO applicants(id) VALUES({})",
        user_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't insert into table `applicants`: {}", e)
    }
}

pub fn insert_into_channels(conn: &mut PooledConn, chat_id: i64) {
    let query = format!(
        r"INSERT INTO channels(chat_id) VALUES({})",
        chat_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't insert into table `channels`: {}", e)
    }
}

pub fn insert_into_close_appeal_moderators(
    conn: &mut PooledConn, 
    appeal: u32,
    moderator: u32,
    last_message_id: i32,
) {
    let query = format!(
        r"INSERT INTO close_appeal_moderators(id, appeal, last_message_id) VALUES({}, {}, {})",
        moderator,
        appeal,
        last_message_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't insert into table `close_appeal_moderators`: {}", e)
    }
}

pub fn insert_into_closed_appeals(
    conn: &mut PooledConn, 
    appeal_id: u32, 
    date: &(impl Datelike + Timelike),
    solution: &str,
) {
    let query = format!(
        r"INSERT INTO closed_appeals(id, date, solution) VALUES({}, {}, '{}')",
        appeal_id,
        format!("STR_TO_DATE('{}','%d-%m-%Y %H:%i:%s')", self::format_datetime(date)),
        solution,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't insert into table `closed_appeals`: {}", e)
    }
}

pub fn insert_into_unregistered_users(conn: &mut PooledConn, telegram_id: u64) {
    let query = format!(
        r"INSERT INTO unregistered_users(telegram_id) VALUES({})",
        telegram_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't insert into table `appeals`: {}", e)
    }
}

pub fn select_active_appeal(conn: &mut PooledConn) -> Option<Appeal> {
    self::select_active_appeals(conn).into_iter().next()
}

pub fn select_active_appeals(conn: &mut PooledConn) -> Vec<Appeal> {
    match conn.query_map(r"SELECT * FROM appeals WHERE status != 0;", |e| e) {
        Ok(appeals) => appeals,
        Err(e) => {
            println!("Can't select from table `appeals`: {}", e);
            vec![]
        },
    }
}

pub fn select_appeal(conn: &mut PooledConn) -> Option<Appeal> {
    self::select_appeals(conn).into_iter().next()
}

pub fn select_appeals(conn: &mut PooledConn) -> Vec<Appeal> {
    match conn.query_map(r"SELECT * FROM appeals;", |e| e) {
        Ok(appeals) => appeals,
        Err(e) => {
            println!("Can't select from table `appeals`: {}", e);
            vec![]
        },
    }
}

pub fn select_appeal_by_id(conn: &mut PooledConn, id: u32) -> Option<Appeal> {
    self::select_appeals_by_id(conn, id).into_iter().next()
}

pub fn select_appeals_by_id(conn: &mut PooledConn, id: u32) -> Vec<Appeal> {
    let query = format!(
        r"SELECT * FROM appeals WHERE id = {};",
        id,
    );

    match conn.query_map(query, |e| e) {
        Ok(appeals) => appeals,
        Err(e) => {
            println!("Can't select from table `appeals`: {}", e);
            vec![]
        },
    }
}

pub fn select_appeal_by_status(conn: &mut PooledConn, status: u32) -> Option<Appeal> {
    self::select_appeals_by_status(conn, status).into_iter().next()
}

pub fn select_appeals_by_status(conn: &mut PooledConn, status: u32) -> Vec<Appeal> {
    let query = format!(
        r"SELECT * FROM appeals WHERE status = {};",
        status,
    );

    match conn.query_map(query, |e| e) {
        Ok(appeals) => appeals,
        Err(e) => {
            println!("Can't select from table `appeals`: {}", e);
            vec![]
        },
    }
}

pub fn select_applicant(conn: &mut PooledConn) -> Option<Applicant> {
    self::select_applicants(conn).into_iter().next()
}

pub fn select_applicants(conn: &mut PooledConn) -> Vec<Applicant> {
    match conn.query_map(r"SELECT * FROM applicants;", |e| e) {
        Ok(applicants) => applicants,
        Err(e) => {
            println!("Can't select from table `applicants`: {}", e);
            vec![]
        },
    }
}

pub fn select_applicant_by_id(conn: &mut PooledConn, user_id: u32) -> Option<Applicant> {
    self::select_applicants_by_id(conn, user_id).into_iter().next()
}

pub fn select_applicants_by_id(conn: &mut PooledConn, user_id: u32) -> Vec<Applicant> {
    let query = format!(
        r"SELECT * FROM applicants WHERE id = '{}';", 
        user_id,
    );

    match conn.query_map(query, |e| e) {
        Ok(applicants) => applicants,
        Err(e) => {
            println!("Can't select from table `applicants`: {}", e);
            vec![]
        },
    }
}

pub fn select_channel(conn: &mut PooledConn) -> Option<Channel> {
    self::select_channels(conn).into_iter().next()
}

pub fn select_channels(conn: &mut PooledConn) -> Vec<Channel> {
    match conn.query_map(r"SELECT * FROM channels;", |e| e) {
        Ok(channels) => channels,
        Err(e) => {
            println!("Can't select from table `channels`: {}", e);
            vec![]
        },
    }
}

pub fn select_close_appeal_moderator_by_id(conn: &mut PooledConn, user_id: u32) -> Option<CloseAppealModerator> {
    self::select_close_appeal_moderators_by_id(conn, user_id).into_iter().next()
}

pub fn select_close_appeal_moderators_by_id(conn: &mut PooledConn, user_id: u32) -> Vec<CloseAppealModerator> {
    let query = format!(
        r"SELECT * FROM close_appeal_moderators WHERE id = '{}';", 
        user_id,
    );

    match conn.query_map(query, |e| e) {
        Ok(moderators) => moderators,
        Err(e) => {
            println!("Can't select from table `close_appeal_moderators`: {}", e);
            vec![]
        },
    }
}

pub fn select_closed_appeal(conn: &mut PooledConn) -> Option<ClosedAppeal> {
    self::select_closed_appeals(conn).into_iter().next()
}

pub fn select_closed_appeals(conn: &mut PooledConn) -> Vec<ClosedAppeal> {
    match conn.query_map(r"SELECT * FROM closed_appeals;", |e| e) {
        Ok(appeals) => appeals,
        Err(e) => {
            println!("Can't select from table `closed_appeals`: {}", e);
            vec![]
        },
    }
}

pub fn select_closed_appeal_by_id(conn: &mut PooledConn, id: u32) -> Option<ClosedAppeal> {
    self::select_closed_appeals_by_id(conn, id).into_iter().next()
}

pub fn select_closed_appeals_by_id(conn: &mut PooledConn, id: u32) -> Vec<ClosedAppeal> {
    let query = format!(
        r"SELECT * FROM closed_appeals WHERE id = {};", 
        id,
    );

    match conn.query_map(query, |e| e) {
        Ok(appeals) => appeals,
        Err(e) => {
            println!("Can't select from table `closed_appeals`: {}", e);
            vec![]
        },
    }
}

pub fn select_registered_user(conn: &mut PooledConn) -> Option<RegisteredUser> {
    self::select_registered_users(conn).into_iter().next()
}

pub fn select_registered_users(conn: &mut PooledConn) -> Vec<RegisteredUser> {
    match conn.query_map(r"SELECT * FROM registered_users;", |e| e) {
        Ok(applicants) => applicants,
        Err(e) => {
            println!("Can't select from table `registered_users`: {}", e);
            vec![]
        },
    }
}

pub fn select_registered_user_by_id(conn: &mut PooledConn, id: u32) -> Option<RegisteredUser> {
    self::select_registered_users_by_id(conn, id).into_iter().next()
}

pub fn select_registered_users_by_id(conn: &mut PooledConn, id: u32) -> Vec<RegisteredUser> {
    let query = format!(
        r"SELECT * FROM registered_users WHERE id = {};",
        id,
    );

    match conn.query_map(query, |e| e) {
        Ok(users) => users,
        Err(e) => {
            println!("Can't select from table `registered_users`: {}", e);
            vec![]
        },
    }
}

pub fn select_registered_user_by_name(conn: &mut PooledConn, name: &str) -> Option<RegisteredUser> {
    self::select_registered_users_by_name(conn, name).into_iter().next()
}

pub fn select_registered_users_by_name(conn: &mut PooledConn, name: &str) -> Vec<RegisteredUser> {
    let query = format!(
        r"SELECT * FROM registered_users WHERE name = '{}';",
        name,
    );

    match conn.query_map(query, |e| e) {
        Ok(users) => users,
        Err(e) => {
            println!("Can't select from table `registered_users`: {}", e);
            vec![]
        },
    }
}

pub fn select_registered_user_by_cell_phone_number(
    conn: &mut PooledConn,
    phone_number: &str,
) -> Option<RegisteredUser> {
    self::select_registered_users_by_cell_phone_number(conn, phone_number).into_iter().next()
}

pub fn select_registered_users_by_cell_phone_number(
    conn: &mut PooledConn, 
    phone_number: &str,
) -> Vec<RegisteredUser> {
    let query = format!(
        r"SELECT * FROM registered_users WHERE cell_phone_number = '{}';", 
        phone_number,
    );

    match conn.query_map(query, |e| e) {
        Ok(users) => users,
        Err(e) => {
            println!("Can't select from table `registered_users`: {}", e);
            vec![]
        },
    }
}

pub fn select_registered_user_by_telegram_id(conn: &mut PooledConn, telegram_id: u64) -> Option<RegisteredUser> {
    self::select_registered_users_by_telegram_id(conn, telegram_id).into_iter().next()
}

pub fn select_registered_users_by_telegram_id(conn: &mut PooledConn, telegram_id: u64) -> Vec<RegisteredUser> {
    let query = format!(
        r"SELECT * FROM registered_users WHERE telegram_id = {};",
        telegram_id,
    );

    match conn.query_map(query, |e| e) {
        Ok(users) => users,
        Err(e) => {
            println!("Can't select from table `registered_users`: {}", e);
            vec![]
        },
    }
}

pub fn select_unregistered_user(conn: &mut PooledConn) -> Option<UnregisteredUser> {
    self::select_unregistered_users(conn).into_iter().next()
}

pub fn select_unregistered_users(conn: &mut PooledConn) -> Vec<UnregisteredUser> {
    match conn.query_map(r"SELECT * FROM unregistered_users;", |e| e) {
        Ok(applicants) => applicants,
        Err(e) => {
            println!("Can't select from table `unregistered_users`: {}", e);
            vec![]
        },
    }
}

pub fn select_unregistered_user_by_telegram_id(conn: &mut PooledConn, telegram_id: u64) -> Option<UnregisteredUser> {
    self::select_unregistered_users_by_telegram_id(conn, telegram_id).into_iter().next()
}

pub fn select_unregistered_users_by_telegram_id(conn: &mut PooledConn, telegram_id: u64) -> Vec<UnregisteredUser> {
    let query = format!(
        r"SELECT * FROM unregistered_users WHERE telegram_id = {};",
        telegram_id,
    );

    match conn.query_map(query, |e| e) {
        Ok(users) => users,
        Err(e) => {
            println!("Can't select from table `unregistered_users`: {}", e);
            vec![]
        },
    }
}

pub fn update_appeals_last_status_moderator(conn: &mut PooledConn, id: u32, last_status_moderator: u32) {
    let query = format!(
        r"UPDATE appeals SET last_status_moderator = {} WHERE id = {};",
        last_status_moderator,
        id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `appeals`: {}", e);
    }
}

pub fn update_appeals_status(conn: &mut PooledConn, id: u32, status: u32) {
    let query = format!(
        r"UPDATE appeals SET status = {} WHERE id = {};",
        status,
        id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `appeals`: {}", e);
    }
}

pub fn update_applicants_location(conn: &mut PooledConn, id: u32, location: u32) {
    let query = format!(
        r"UPDATE applicants SET location = {} WHERE id = {};",
        location,
        id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `applicants`: {}", e);
    }
}

pub fn update_applicants_problem(conn: &mut PooledConn, id: u32, problem: &str) {
    let query = format!(
        r"UPDATE applicants SET problem = '{}' WHERE id = {};",
        problem,
        id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `applicants`: {}", e);
    }
}

pub fn update_applicants_room(conn: &mut PooledConn, id: u32, room: &str) {
    let query = format!(
        r"UPDATE applicants SET room = '{}' WHERE id = {};",
        room,
        id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `applicants`: {}", e);
    }
}

pub fn update_registered_users_telegram_id(conn: &mut PooledConn, id: u32, telegram_id: u64) {
    let query = format!(
        r"UPDATE registered_users SET telegram_id = '{}' WHERE id = {};",
        telegram_id,
        id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `registered_users`: {}", e);
    }
}

pub fn update_unregistered_users_name(conn: &mut PooledConn, telegram_id: u64, name: &str) {
    let query = format!(
        r"UPDATE unregistered_users SET name = '{}' WHERE telegram_id = {};",
        name,
        telegram_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `registered_users`: {}", e);
    }
}

pub fn update_unregistered_users_num_attempts_to_enter(
    conn: &mut PooledConn,
    telegram_id: u64,
    num_attempts_to_enter: u32,
) {
    let query = format!(
        r"UPDATE unregistered_users SET num_attempts_to_enter = {} WHERE telegram_id = {};",
        num_attempts_to_enter,
        telegram_id,
    );

    if let Err(e) = conn.query_drop(query) {
        println!("Can't update table `unregistered_users`: {}", e);
    }
}

fn format_datetime(date: &(impl Datelike + Timelike)) -> String {
    format!(
        "{:02}-{:02}-{:04} {:02}:{:02}:{:02}",
        date.day(),
        date.month(),
        date.year(),
        date.hour(),
        date.minute(),
        date.second(),
    )
}
