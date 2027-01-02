import re

_LEET_MAP = str.maketrans({
    "0": "о",
    "1": "и",
    "3": "е",
    "4": "а",
    "6": "б",
    "7": "т",
    "8": "в",
    "@": "а",
    "$": "с",
    "a": "а",
    "b": "в",
    "c": "с",
    "e": "е",
    "h": "н",
    "k": "к",
    "m": "м",
    "o": "о",
    "p": "р",
    "t": "т",
    "x": "х",
    "y": "у",
})

_ZERO_WIDTH_RE = re.compile(r"[\u200b-\u200f\u202a-\u202e\u2060\ufeff]")
_URL_RE = re.compile(r"(?:https?://|www\.|t\.me/|discord\.gg/|bit\.ly/)", re.IGNORECASE)
_REPEAT_RE = re.compile(r"(.)\1{9,}", re.UNICODE)

# Patterns for blocking 18+ / NSFW, gore, extreme violence, self-harm, drugs, and severe hate speech
_BLOCKED_PATTERNS = [
    # 18+ / NSFW / sexual content (RU + EN)
    r"\b(?:порн[оауы]|porn(?:hub|o)?|хентай|hentai|nsfw|onlyfans|онлифанс|xxx|xvideos|xnxx|brazzers|erotic|эрот[иы]к|нюдс|nudes?|интим|минет|blowjob|anal|анал|вагин|пенис|хуй|хуя|хуе|пизд|ебат|ебан|ёбан|ебл[оа]|блят|бляд|сучк|шлюх|шмар|проститут|секс[ауе]?\s*(?:видео|чат|услуг|с\s+детьми)|изнасил|rape|incest|инцест|зоофил|некрофил|педофил|pedophil|child\s*porn|cp\s*links?|лоликон|lolicon|furry\s*porn|rule\s*34|r34|dickpic|pussy|cock|cumshot|deepthroat|dildo|дилдо|вибратор|мастурб|дроч[иу]|сперм[ауы]|orgasm|оргазм)\w*",
    # Gore / extreme violence / self-harm / suicide / terrorism / drugs
    r"\b(?:расчлен[её]н|gore|snuff|снафф|бесчеловечн|отреж[уь]\s+голову|обезглав|behead|кишк[иа]\s+наруж|труп[ыа]\s+фото|выстрел\s+в\s+голову|убью\s+тебя|перережь\s+вены|вскрой\s+вены|суицид|suicid|самоубийств|повесься|прыгни\s+с\s+крыши|убейся|kill\s+yourself|kys|теракт|бомбу\s+сделать|изготовить\s+бомбу|наркот|героин|кокаин|мефедрон|амфетамин|спайс|соль\s+купить|закладк[иа]|hydra\s*onion|kraken\s*onion)\w*",
    # Severe hate speech / slurs
    r"\b(?:ниггер|нигер|nigger|nigga|жидовск|хач[ие]|чурк[аи]|пидор|пидар|педик|faggot|retard|даун[ауе]?\b|нацист\s+сила|хайль\s+гитлер|heil\s+hitler|зиг\s+хайль|sieg\s+heil|смерть\s+(?:евре|русск|украин|негр|мусульман|христиан))",
]

_BLOCKED_REGEX = [re.compile(p, re.IGNORECASE | re.UNICODE) for p in _BLOCKED_PATTERNS]

_BLOCKED_EN_COMPACT = (
    "pornhub", "xvideos", "xnxx", "brazzers", "onlyfans", "hentai", "rule34",
    "pedophile", "childporn", "cpvideo", "bestgore", "liveleak", "killyourself",
)


def _normalize_text(text: str) -> tuple[str, str]:
    cleaned = _ZERO_WIDTH_RE.sub("", text or "")
    lower = cleaned.lower()
    ru_norm = lower.translate(_LEET_MAP)
    compact = re.sub(r"[^a-zа-яё0-9]+", "", lower)
    return f"{lower}\n{ru_norm}", compact


def moderate_comment_text(raw: str) -> tuple[bool, str]:
    """Deterministic non-AI moderation for public build comments."""
    if raw is None:
        return False, "Комментарий пуст"
    text = _ZERO_WIDTH_RE.sub("", str(raw)).strip()
    if len(text) < 2:
        return False, "Комментарий слишком короткий (минимум 2 символа)"
    if len(text) > 600:
        return False, "Комментарий слишком длинный (максимум 600 символов)"
    if _REPEAT_RE.search(text):
        return False, "Комментарий похож на спам (слишком много повторяющихся символов)"
    if _URL_RE.search(text):
        return False, "Ссылки в комментариях запрещены"

    letters = [c for c in text if c.isalpha()]
    if len(letters) >= 16:
        upper = sum(1 for c in letters if c.isupper())
        if upper / len(letters) > 0.85:
            return False, "Не пишите весь комментарий заглавными буквами"

    normalized, compact = _normalize_text(text)
    for rx in _BLOCKED_REGEX:
        if rx.search(normalized):
            return False, "Комментарий отклонён модерацией (запрещённый контент, 18+ или оскорбления)"
    for token in _BLOCKED_EN_COMPACT:
        if token in compact:
            return False, "Комментарий отклонён модерацией (запрещённый контент 18+ или жесть)"

    return True, ""
