# SupportBot

Бот для Telegram, собирающий заявки в техподдержку. Представляет собой интерактивное приложение внутри мессенджера с
возможностью привязкой к каналам для рассылки изменений.

![Alt text](screenshot.png)

## Сборка и настройка

Для сборки и работы бота требуется cargo, MariaDB/MySQL. Также понадобится сам аккаунт бота из Telegram (BotFather) и токен к нему.
Всё собиралось и тестировалось под GNU/Linux и не-root пользователем.

```bash
cargo build --release
```

Создаем пользователя и базу данных в MySQL, перед экзешником.

```bash
sudo mysql
CREATE USER mybot@localhost IDENTIFIED BY 'password';
CREATE DATABASE mybot_db CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
GRANT ALL PRIVILEGES ON mybot_db.* TO mybot@localhost;
```

Запускаем экзешник.

```bash
target/release/telegram_bot --db mybot:password@127.0.0.1:3306:/mybot_db --token <токен_бота>
```

Не выключая бота, создаем пользователя/пользователей.

```bash
mysql -u mybot -p 'password'
USE mybot_db;
INSERT INTO registered_users(name, cell_phone_number, work_phone_number) VALUES('имя_пользователя', '89001234567', 1234);
```
