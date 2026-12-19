//! What players read, per `language` of `config.toml`. Errors are plain text; colors and
//! buttons are added where the texts are used. `{name}` placeholders are filled by `fill`.

#[derive(Debug)]
pub struct Messages {
    pub players_only: &'static str,
    pub invalid_name: &'static str,
    /// `{limit}`
    pub limit_reached: &'static str,
    /// `{name}`
    pub overwrite_warning: &'static str,
    /// `{seconds}`
    pub overwrite_confirm: &'static str,
    pub click_here: &'static str,
    /// `{name}`
    pub overwrite_hover: &'static str,
    pub home_set: &'static str,
    /// `{name}`
    pub home_updated: &'static str,
    /// `{name}`
    pub home_not_found: &'static str,
    /// `{home}`, `{player}`
    pub admin_home_not_found: &'static str,
    /// `{name}`
    pub world_not_loaded: &'static str,
    pub cross_dimension: &'static str,
    pub teleported: &'static str,
    pub teleport_failed: &'static str,
    /// `{name}`
    pub home_deleted: &'static str,
    pub no_homes: &'static str,
    /// `{count}`, `{limit}`
    pub homes_list: &'static str,
    pub home_click_hover: &'static str,
    pub delhome_usage: &'static str,
    pub admin_usage: &'static str,
    pub visit_usage: &'static str,
    /// `{name}`
    pub player_not_found: &'static str,
    /// `{player}`, `{limit}`
    pub max_limit: &'static str,
    /// `{player}`
    pub min_limit: &'static str,
    /// `{player}`, `{from}`, `{to}`
    pub limit_increased: &'static str,
    /// `{player}`, `{from}`, `{to}`
    pub limit_decreased: &'static str,
    /// `{limit}`
    pub your_limit_increased: &'static str,
    /// `{limit}`
    pub your_limit_decreased: &'static str,
    /// `{home}`, `{player}`
    pub auto_deleted: &'static str,
    /// `{home}`
    pub auto_deleted_notify: &'static str,
    /// `{player}`
    pub admin_info_header: &'static str,
    /// `{count}`, `{limit}`
    pub admin_info_count: &'static str,
    pub admin_info_none: &'static str,
    pub admin_info_names: &'static str,
    pub admin_visit_hover: &'static str,
    /// `{player}`, `{home}`
    pub admin_teleported: &'static str,
}

pub const EN: Messages = Messages {
    players_only: "This command can only be used by players!",
    invalid_name: "Invalid home name. Use letters, numbers, underscores, or hyphens (up to 30 characters).",
    limit_reached: "You have reached your home limit of {limit}.",
    overwrite_warning: "You already have a home named '{name}'. Setting it again will move it here.",
    overwrite_confirm: "Run the command again within {seconds} seconds to confirm, or ",
    click_here: "[click here]",
    overwrite_hover: "Overwrite home '{name}'",
    home_set: "Home set.",
    home_updated: "Home '{name}' updated.",
    home_not_found: "Home '{name}' not found.",
    admin_home_not_found: "Home '{home}' not found for player '{player}'.",
    world_not_loaded: "Home '{name}' is in a world that is not loaded.",
    cross_dimension: "You cannot teleport to this home as it is in a different dimension.",
    teleported: "Teleported to your home.",
    teleport_failed: "Teleportation failed.",
    home_deleted: "Home '{name}' deleted.",
    no_homes: "You have no homes set. Use /sethome [name]",
    homes_list: "Your homes ({count}/{limit}): ",
    home_click_hover: "Click to use command.",
    delhome_usage: "Usage: /delhome <name>",
    admin_usage: "Usage: /homeadmin <increase|decrease|get|visit> <player> [home_name]",
    visit_usage: "Usage: /homeadmin visit <player> <home_name>",
    player_not_found: "Player '{name}' not found. Make sure the name is spelled correctly.",
    max_limit: "{player} is already at the maximum home limit ({limit}).",
    min_limit: "{player} is already at the minimum home limit (1).",
    limit_increased: "Increased {player}'s home limit from {from} to {to}.",
    limit_decreased: "Decreased {player}'s home limit from {from} to {to}.",
    your_limit_increased: "Your home limit has been increased to {limit}.",
    your_limit_decreased: "Your home limit has been decreased to {limit}.",
    auto_deleted: "Auto-deleted home '{home}' from {player}.",
    auto_deleted_notify: "Your home '{home}' was deleted due to a limit decrease.",
    admin_info_header: "{player}'s home info:",
    admin_info_count: "  Current homes: {count} / {limit}",
    admin_info_none: "  No homes set.",
    admin_info_names: "  Home names: ",
    admin_visit_hover: "Click to teleport to this home",
    admin_teleported: "Teleported to {player}'s home '{home}'.",
};

pub const RU: Messages = Messages {
    players_only: "Эту команду могут использовать только игроки!",
    invalid_name: "Недопустимое имя дома. Используй буквы, цифры, подчёркивания или дефисы (до 30 символов).",
    limit_reached: "Достигнут лимит домов: {limit}.",
    overwrite_warning: "У тебя уже есть дом с именем '{name}'. Если поставить его снова, он переместится сюда.",
    overwrite_confirm: "Введи команду ещё раз в течение {seconds} с, чтобы подтвердить, или ",
    click_here: "[нажми сюда]",
    overwrite_hover: "Перезаписать дом '{name}'",
    home_set: "Дом установлен.",
    home_updated: "Дом '{name}' обновлён.",
    home_not_found: "Дом '{name}' не найден.",
    admin_home_not_found: "У игрока {player} нет дома '{home}'.",
    world_not_loaded: "Дом '{name}' находится в мире, который не загружен.",
    cross_dimension: "Нельзя телепортироваться в этот дом: он в другом измерении.",
    teleported: "Ты телепортирован домой.",
    teleport_failed: "Телепортация не удалась.",
    home_deleted: "Дом '{name}' удалён.",
    no_homes: "У тебя нет домов. Поставь: /sethome [имя]",
    homes_list: "Твои дома ({count}/{limit}): ",
    home_click_hover: "Нажми, чтобы подставить команду.",
    delhome_usage: "Использование: /delhome <имя>",
    admin_usage: "Использование: /homeadmin <increase|decrease|get|visit> <игрок> [имя_дома]",
    visit_usage: "Использование: /homeadmin visit <игрок> <имя_дома>",
    player_not_found: "Игрок '{name}' не найден. Проверь, правильно ли написано имя.",
    max_limit: "У {player} уже максимальный лимит домов ({limit}).",
    min_limit: "У {player} уже минимальный лимит домов (1).",
    limit_increased: "Лимит домов для {player} увеличен с {from} до {to}.",
    limit_decreased: "Лимит домов для {player} уменьшен с {from} до {to}.",
    your_limit_increased: "Твой лимит домов увеличен до {limit}.",
    your_limit_decreased: "Твой лимит домов уменьшен до {limit}.",
    auto_deleted: "Дом '{home}' автоматически удалён у {player}.",
    auto_deleted_notify: "Твой дом '{home}' удалён из-за уменьшения лимита.",
    admin_info_header: "Дома игрока {player}:",
    admin_info_count: "  Сейчас домов: {count} / {limit}",
    admin_info_none: "  Домов нет.",
    admin_info_names: "  Названия домов: ",
    admin_visit_hover: "Нажми, чтобы телепортироваться в этот дом",
    admin_teleported: "Ты телепортирован в дом '{home}' игрока {player}.",
};

/// The messages of a language, or `None` for an unknown one.
pub fn by_language(language: &str) -> Option<&'static Messages> {
    match language {
        "en" => Some(&EN),
        "ru" => Some(&RU),
        _ => None,
    }
}

/// `template` with each `{key}` replaced by its value, in one pass: a value that contains
/// `{key}` stays as it is.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let value = after.find('}').and_then(|end| {
            let (_, value) = values.iter().find(|(key, _)| *key == &after[..end])?;
            Some((end, value))
        });
        match value {
            Some((end, value)) => {
                out.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders() {
        assert_eq!(
            fill(EN.limit_reached, &[("limit", "3")]),
            "You have reached your home limit of 3."
        );
        assert_eq!(
            fill(
                RU.limit_increased,
                &[("player", "Вася"), ("from", "1"), ("to", "2")]
            ),
            "Лимит домов для Вася увеличен с 1 до 2."
        );
        // A value that looks like a placeholder stays as it is.
        assert_eq!(
            fill(RU.auto_deleted, &[("home", "{player}"), ("player", "Вася")]),
            "Дом '{player}' автоматически удалён у Вася."
        );
    }

    #[test]
    fn languages() {
        assert_eq!(by_language("ru").map(|m| m.home_set), Some(RU.home_set));
        assert_eq!(by_language("en").map(|m| m.home_set), Some(EN.home_set));
        assert!(by_language("de").is_none());
    }
}
