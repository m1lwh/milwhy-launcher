// Embedded animation frames for both mascot characters.
use crate::mascot::season::Season;

pub fn amogus_animation_sheet_bytes(season: Season, name: &str) -> Option<&'static [u8]> {
    Some(match (season, name) {
        (Season::Winter, "idle") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/idle.png")
        }
        (Season::Winter, "idle-blink") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/idle-blink.png")
        }
        (Season::Winter, "sit-idle") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/sit-idle.png")
        }
        (Season::Winter, "sleep-deep") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/sleep-deep.png")
        }
        (Season::Winter, "walk-left") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/walk-left.png")
        }
        (Season::Winter, "walk-right") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/walk-right.png")
        }
        (Season::Winter, "wave") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/wave.png")
        }
        (Season::Winter, "happy") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/happy.png")
        }
        (Season::Winter, "surprised") => {
            include_bytes!("../../resources/mascot/amogus/winter/animations/surprised.png")
        }
        (Season::Spring, "idle") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/idle.png")
        }
        (Season::Spring, "idle-blink") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/idle-blink.png")
        }
        (Season::Spring, "sit-idle") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/sit-idle.png")
        }
        (Season::Spring, "sleep-deep") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/sleep-deep.png")
        }
        (Season::Spring, "walk-left") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/walk-left.png")
        }
        (Season::Spring, "walk-right") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/walk-right.png")
        }
        (Season::Spring, "wave") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/wave.png")
        }
        (Season::Spring, "happy") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/happy.png")
        }
        (Season::Spring, "surprised") => {
            include_bytes!("../../resources/mascot/amogus/spring/animations/surprised.png")
        }
        (Season::Summer, "idle") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/idle.png")
        }
        (Season::Summer, "idle-blink") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/idle-blink.png")
        }
        (Season::Summer, "sit-idle") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/sit-idle.png")
        }
        (Season::Summer, "sleep-deep") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/sleep-deep.png")
        }
        (Season::Summer, "walk-left") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/walk-left.png")
        }
        (Season::Summer, "walk-right") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/walk-right.png")
        }
        (Season::Summer, "wave") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/wave.png")
        }
        (Season::Summer, "happy") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/happy.png")
        }
        (Season::Summer, "surprised") => {
            include_bytes!("../../resources/mascot/amogus/summer/animations/surprised.png")
        }
        (Season::Autumn, "idle") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/idle.png")
        }
        (Season::Autumn, "idle-blink") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/idle-blink.png")
        }
        (Season::Autumn, "sit-idle") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/sit-idle.png")
        }
        (Season::Autumn, "sleep-deep") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/sleep-deep.png")
        }
        (Season::Autumn, "walk-left") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/walk-left.png")
        }
        (Season::Autumn, "walk-right") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/walk-right.png")
        }
        (Season::Autumn, "wave") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/wave.png")
        }
        (Season::Autumn, "happy") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/happy.png")
        }
        (Season::Autumn, "surprised") => {
            include_bytes!("../../resources/mascot/amogus/autumn/animations/surprised.png")
        }
        _ => return None,
    })
}

pub fn animation_bytes(season: Season, name: &str) -> Option<&'static [u8]> {
    Some(match (season, name) {
        (Season::Winter, "idle") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/idle.gif")
        }
        (Season::Winter, "idle-blink") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/idle-blink.gif")
        }
        (Season::Winter, "sit-idle") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/sit-idle.gif")
        }
        (Season::Winter, "sleep-deep") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/sleep-deep.gif")
        }
        (Season::Winter, "walk-left") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/walk-left.gif")
        }
        (Season::Winter, "walk-right") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/walk-right.gif")
        }
        (Season::Winter, "wave") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/wave.gif")
        }
        (Season::Winter, "happy") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/happy.gif")
        }
        (Season::Winter, "surprised") => {
            include_bytes!("../../resources/mascot/seasons/winter/animations/surprised.gif")
        }
        (Season::Spring, "idle") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/idle.gif")
        }
        (Season::Spring, "idle-blink") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/idle-blink.gif")
        }
        (Season::Spring, "sit-idle") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/sit-idle.gif")
        }
        (Season::Spring, "sleep-deep") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/sleep-deep.gif")
        }
        (Season::Spring, "walk-left") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/walk-left.gif")
        }
        (Season::Spring, "walk-right") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/walk-right.gif")
        }
        (Season::Spring, "wave") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/wave.gif")
        }
        (Season::Spring, "happy") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/happy.gif")
        }
        (Season::Spring, "surprised") => {
            include_bytes!("../../resources/mascot/seasons/spring/animations/surprised.gif")
        }
        (Season::Summer, "idle") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/idle.gif")
        }
        (Season::Summer, "idle-blink") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/idle-blink.gif")
        }
        (Season::Summer, "sit-idle") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/sit-idle.gif")
        }
        (Season::Summer, "sleep-deep") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/sleep-deep.gif")
        }
        (Season::Summer, "walk-left") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/walk-left.gif")
        }
        (Season::Summer, "walk-right") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/walk-right.gif")
        }
        (Season::Summer, "wave") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/wave.gif")
        }
        (Season::Summer, "happy") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/happy.gif")
        }
        (Season::Summer, "surprised") => {
            include_bytes!("../../resources/mascot/seasons/summer/animations/surprised.gif")
        }
        (Season::Autumn, "idle") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/idle.gif")
        }
        (Season::Autumn, "idle-blink") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/idle-blink.gif")
        }
        (Season::Autumn, "sit-idle") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/sit-idle.gif")
        }
        (Season::Autumn, "sleep-deep") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/sleep-deep.gif")
        }
        (Season::Autumn, "walk-left") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/walk-left.gif")
        }
        (Season::Autumn, "walk-right") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/walk-right.gif")
        }
        (Season::Autumn, "wave") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/wave.gif")
        }
        (Season::Autumn, "happy") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/happy.gif")
        }
        (Season::Autumn, "surprised") => {
            include_bytes!("../../resources/mascot/seasons/autumn/animations/surprised.gif")
        }
        _ => return None,
    })
}
