# -*- coding: utf-8 -*-
"""Render the battle-log mock (before/after) to a PNG with Pillow."""
from PIL import Image, ImageDraw, ImageFont

S = 2
BODY = 10 * S
NOTE = 9 * S
TURN = 10 * S
HDR = 14 * S
CHDR = 12 * S
TITLE = 15 * S

C = {
    "body": "#abbba5", "muted": "#91a59a", "gold": "#d8b36c", "green": "#83b997",
    "who": "#e8f0e8", "card": "#f0dcae", "dmg": "#ff6b5e", "life": "#e0a48a",
    "heal": "#5fd08a", "armor": "#d8c37a", "buff": "#7fc4ff", "kw": "#c7a6ff",
    "freeze": "#8fd8ef", "silence": "#b9b9b9", "death": "#e08a8a",
    "secret": "#c7a6ff", "draw": "#9fc9ff", "burn": "#ff9f68", "note": "#788c80",
    "sep": "#22372b", "panel": "#14231f", "line": "#31443b", "page": "#101d1c",
    "subbar": "#2b4033", "badgebg": "#1d2f26",
}

FONTS = {
    (BODY, False): "C:/Windows/Fonts/msyh.ttc",
    (BODY, True): "C:/Windows/Fonts/msyhbd.ttc",
}
_cache = {}
def font(size, bold=False):
    key = (size, bold)
    if key not in _cache:
        path = "C:/Windows/Fonts/msyhbd.ttc" if bold else "C:/Windows/Fonts/msyh.ttc"
        _cache[key] = ImageFont.truetype(path, size)
    return _cache[key]

def atom(text, color, bold=False, badge=False):
    return (text, color, bold, badge)

def segs(*items):
    """items: ("text", "color") or ("text", "color", True) or badge("x")"""
    out = []
    for it in items:
        if len(it) == 3 and it[2] == "badge":
            out.append(atom(it[0], "kw", False, True))
        elif len(it) == 3:
            out.append(atom(it[0], it[1], bool(it[2])))
        else:
            out.append(atom(it[0], it[1], False))
    return out

def wrap(segments, max_w):
    lines, cur, curw = [], [], 0.0
    for (text, color, bold, badge) in segments:
        f = font(NOTE if badge else BODY, bold)
        if badge:
            w = f.getlength(text) + 6 * S
            if cur and curw + w > max_w:
                lines.append(cur); cur, curw = [], 0.0
            cur.append((text, "kw", False, True)); curw += w
            continue
        for ch in text:
            cw = f.getlength(ch)
            if cur and curw + cw > max_w:
                lines.append(cur); cur, curw = [], 0.0
            if cur and cur[-1][1] == color and cur[-1][2] == bold and not cur[-1][3]:
                cur[-1] = (cur[-1][0] + ch, color, bold, False)
            else:
                cur.append((ch, color, bold, False))
            curw += cw
    if cur:
        lines.append(cur)
    return lines

def draw_line(d, x, y, atoms, lh):
    for (text, color, bold, badge) in atoms:
        if badge:
            f = font(NOTE, False)
            w = f.getlength(text) + 6 * S
            d.rounded_rectangle([x, y + 2 * S, x + w, y + lh - 3 * S], radius=2 * S,
                                outline=C["kw"], fill=C["badgebg"], width=max(1, S // 2))
            d.text((x + 3 * S, y + 3 * S), text, font=f, fill=C["kw"])
            x += w + 2 * S
        else:
            f = font(BODY, bold)
            d.text((x, y), text, font=f, fill=C[color])
            x += f.getlength(text)

def draw_panel(blocks, width):
    pad = 18 * S
    inner = width - pad * 2 - 2 * S
    lh = 18 * S
    sub_lh = 17 * S
    head_h = 21 * S + HDR + 10 * S
    note_h = NOTE + 12 * S + 14 * S
    # measure
    rows = []
    y = head_h + note_h
    for kind, paras in blocks:
        if kind == "turn":
            lines = wrap(paras[0], inner)
            h = 15 * S + len(lines) * (TURN + 6 * S)
            rows.append(("turn", lines, y, h)); y += h
        else:
            h = 7 * S * 2
            block = []
            for idx, p in enumerate(paras):
                lines = wrap(p, inner - (10 * S if idx else 0))
                bh = len(lines) * (sub_lh if idx else lh)
                block.append((idx, lines, bh))
                h += bh + (2 * S if idx else 0)
            rows.append(("entry", block, y, h)); y += h
    total = y + 14 * S

    img = Image.new("RGBA", (width, total), C["panel"])
    d = ImageDraw.Draw(img)
    d.text((pad, 21 * S), "对局记录", font=font(HDR, True), fill="#e7e9df")
    d.text((width - pad - 14 * S, 21 * S), "×", font=font(HDR), fill=C["muted"])
    d.text((pad, 21 * S + HDR + 10 * S), "只记录你可以知道的事。", font=font(NOTE), fill=C["muted"])

    for row in rows:
        if row[0] == "turn":
            _, lines, ry, rh = row
            ty = ry + 15 * S
            for ln in lines:
                draw_line(d, pad, ty, ln, lh)
                ty += TURN + 6 * S
            d.line([pad, ry + rh - 1, width - pad, ry + rh - 1], fill=C["sep"], width=S)
        else:
            _, block, ry, rh = row
            cy = ry + 7 * S
            for idx, lines, bh in block:
                if idx:
                    d.line([pad, cy + S, pad, cy + bh - 2 * S], fill=C["subbar"], width=2 * S)
                    cx = pad + 10 * S
                else:
                    cx = pad
                for ln in lines:
                    draw_line(d, cx, cy, ln, sub_lh if idx else lh)
                    cy += sub_lh if idx else lh
            d.line([pad, ry + rh - 1, width - pad, ry + rh - 1], fill=C["sep"], width=S)

    d.rounded_rectangle([0, 0, width - 1, total - 1], radius=10 * S, outline=C["line"], width=S)
    return img

def plain(text):
    return [("entry", [segs((text, "body"))])]

RIGHT = [
    ("turn", [segs(("—— 第 3 回合 · 对手的回合 ——", "gold", True))]),
    ("entry", [
        segs(("对手 ", "who"), ("施放 ", "body"), ("火球术", "card")),
        segs(("你的英雄 受到 ", "who"), ("6", "dmg", True), (" 点伤害 ", "body"), ("（生命 30 → 24）", "life")),
    ]),
    ("entry", [segs(("对手 ", "who"), ("召唤了 ", "body"), ("石牙野猪", "card"), (" 2/1", "note"))]),
    ("turn", [segs(("—— 第 4 回合 · 你的回合 ——", "gold", True))]),
    ("entry", [
        segs(("你的 ", "who"), ("冰风雪人", "card"), (" 攻击 ", "body"), ("对手的 ", "who"), ("石牙野猪", "card")),
        segs(("石牙野猪", "card"), (" 受到 ", "body"), ("2", "dmg", True), (" 点伤害 ", "body"), ("（生命 3 → 1）", "life")),
        segs(("冰风雪人", "card"), (" 受到 ", "body"), ("1", "dmg", True), (" 点伤害 ", "body"), ("（生命 3 → 2）", "life")),
    ]),
    ("entry", [segs(("对手的 ", "who"), ("石牙野猪", "card"), (" ", "body"), ("被消灭", "death"))]),
    ("turn", [segs(("—— 第 5 回合 · 对手的回合 ——", "gold", True))]),
    ("entry", [
        segs(("对手 ", "who"), ("施放 ", "body"), ("烈焰风暴", "card")),
        segs(("麦田傀儡", "card"), (" 受到 ", "body"), ("4", "dmg", True), (" 点伤害 ", "body"), ("（生命 5 → 1）", "life")),
        segs(("冰风雪人", "card"), (" 受到 ", "body"), ("4", "dmg", True), (" 点伤害 ", "body"), ("（生命 2 → 0）", "life")),
        segs(("银色侍从", "card"), (" 的 ", "body"), ("圣盾", "kw", "badge"), (" ", "body"), ("被击破，未受到伤害", "armor")),
    ]),
    ("entry", [segs(("你的 ", "who"), ("冰风雪人", "card"), (" ", "body"), ("被消灭", "death"))]),
    ("entry", [
        segs(("麦田傀儡", "card"), (" 的 ", "body"), ("亡语", "kw", "badge"), (" 触发", "body")),
        segs(("你 ", "who"), ("召唤了 ", "body"), ("损坏的傀儡", "card"), (" 2/1 · 召唤失调", "note")),
    ]),
    ("turn", [segs(("—— 第 6 回合 · 你的回合 ——", "gold", True))]),
    ("entry", [
        segs(("你 ", "who"), ("施放 ", "body"), ("寒冰箭", "card")),
        segs(("石牙野猪", "card"), (" 受到 ", "body"), ("3", "dmg", True), (" 点伤害 ", "body"), ("（生命 2 → 0）", "life")),
        segs(("冻结", "freeze"), (" 未保留：目标已死亡", "note")),
    ]),
    ("entry", [
        segs(("你 ", "who"), ("施放 ", "body"), ("铁喙猫头鹰", "card")),
        segs(("对手的 ", "who"), ("战利品贮藏者", "card"), (" ", "body"), ("被沉默", "silence"),
             (" ", "body"), ("亡语", "kw", "badge"), (" ", "body"), ("失效", "silence")),
    ]),
    ("entry", [
        segs(("你 ", "who"), ("使用英雄技能 ", "body"), ("火焰冲击", "card")),
        segs(("对手的英雄 受到 ", "who"), ("1", "dmg", True), (" 点伤害 ", "body"), ("（生命 24 → 23）", "life")),
    ]),
    ("entry", [segs(("你的 ", "who"), ("森金持盾卫士", "card"), (" 获得 ", "body"), ("嘲讽", "kw", "badge"))]),
    ("entry", [segs(("你 ", "who"), ("抽了一张牌：", "body"), ("火球术", "card"), ("（还剩 18 张）", "note"))]),
    ("entry", [segs(("对手 ", "who"), ("抽了一张牌 ", "draw"), ("（手牌 3 张）", "note"))]),
    ("turn", [segs(("—— 第 7 回合 · 对手的回合 ——", "gold", True))]),
    ("entry", [
        segs(("对手的 ", "who"), ("奥秘触发：", "body"), ("寒冰护体", "secret")),
        segs(("对手 ", "who"), ("获得 ", "body"), ("8", "armor", True), (" 点护甲", "armor")),
    ]),
    ("entry", [segs(("你的英雄 受到 ", "who"), ("1", "dmg", True), (" 点伤害 ", "body"),
                    ("（疲劳 1）", "note"), ("（生命 24 → 23）", "life"))]),
    ("entry", [
        segs(("对手的 ", "who"), ("阿莱克丝塔萨", "card"), (" 战吼", "body")),
        segs(("你的 ", "who"), ("剩余生命值成为 ", "body"), ("15", "life", True)),
    ]),
    ("entry", [segs(("对手 的手牌已满，", "body"), ("石牙野猪", "card"), (" ", "body"), ("被弃置", "burn"))]),
    ("entry", [segs(("对局结束 · 你获胜", "death"))]),
]

LEFT_TURNS = {
    0: "第 3 回合 · 对手的回合",
    1: "第 4 回合 · 你的回合",
    2: "第 5 回合 · 对手的回合",
    3: "第 6 回合 · 你的回合",
    4: "第 7 回合 · 对手的回合",
}
LEFT = [
    ("turn", [segs(("第 3 回合 · 对手的回合", "gold", True))]),
    ("entry", [segs(("对手打出 火球术", "body"))]),
    ("entry", [segs(("造成 6 点伤害", "body"))]),
    ("entry", [segs(("对手打出 石牙野猪", "body"))]),
    ("turn", [segs(("第 4 回合 · 你的回合", "gold", True))]),
    ("entry", [segs(("你发起攻击", "body"))]),
    ("entry", [segs(("造成 2 点伤害", "body"))]),
    ("entry", [segs(("造成 1 点伤害", "body"))]),
    ("entry", [segs(("石牙野猪离开战场", "body"))]),
    ("turn", [segs(("第 5 回合 · 对手的回合", "gold", True))]),
    ("entry", [segs(("对手打出 烈焰风暴", "body"))]),
    ("entry", [segs(("造成 4 点伤害", "body"))]),
    ("entry", [segs(("造成 4 点伤害", "body"))]),
    ("entry", [segs(("圣盾被击破", "body"))]),
    ("entry", [segs(("冰风雪人离开战场", "body"))]),
    ("entry", [segs(("召唤了 损坏的傀儡", "body"))]),
    ("turn", [segs(("第 6 回合 · 你的回合", "gold", True))]),
    ("entry", [segs(("你打出 寒冰箭", "body"))]),
    ("entry", [segs(("造成 3 点伤害", "body"))]),
    ("entry", [segs(("角色被冻结", "body"))]),
    ("entry", [segs(("你打出 铁喙猫头鹰", "body"))]),
    ("entry", [segs(("随从被沉默", "body"))]),
    ("entry", [segs(("你使用英雄技能", "body"))]),
    ("entry", [segs(("造成 1 点伤害", "body"))]),
    ("entry", [segs(("一个随从获得了嘲讽", "body"))]),
    ("entry", [segs(("你抽了一张牌：火球术", "body"))]),
    ("entry", [segs(("对手抽了一张牌", "body"))]),
    ("turn", [segs(("第 7 回合 · 对手的回合", "gold", True))]),
    ("entry", [segs(("对手的奥秘触发：寒冰护体", "body"))]),
    ("entry", [segs(("对手获得 8 点护甲", "body"))]),
    ("entry", [segs(("造成 1 点伤害", "body"))]),
    ("entry", [segs(("你的剩余生命值成为 15", "body"))]),
    ("entry", [segs(("对手的手牌已满，石牙野猪被弃置", "body"))]),
    ("entry", [segs(("对局结束", "body"))]),
]

PW = 320 * S
img_r = draw_panel(RIGHT, PW)
img_l = draw_panel(LEFT, PW)
GAP = 26 * S
MARGIN = 30 * S
top = 26 * S + TITLE + 8 * S + NOTE + 22 * S + CHDR + 8 * S
W = MARGIN * 2 + PW * 2 + GAP

LEGEND_MAIN = [("6 点伤害", "dmg", True), ("生命 30 → 24", "life", False), ("恢复 5 点生命", "heal", False),
               ("8 点护甲", "armor", False), ("+2 攻击力", "buff", False), ("寒冰护体", "secret", False),
               ("冻结", "freeze", False), ("被沉默", "silence", False), ("被消灭", "death", False),
               ("火球术", "card", False), ("抽了一张牌", "draw", False), ("被弃置", "burn", False)]
LEGEND_BADGES = ["圣盾", "嘲讽", "冲锋", "风怒", "潜行", "亡语", "剧毒", "法术伤害"]

_probe = ImageDraw.Draw(Image.new("RGB", (10, 10)))

def legend_rows():
    rows, cur, curw = [], [], 0
    for (text, color, bold) in LEGEND_MAIN:
        f = font(BODY, bold)
        w = f.getlength(text) + 26 * S
        if cur and curw + w > W - MARGIN * 2:
            rows.append(cur); cur, curw = [], 0
        cur.append((text, color, bold, False)); curw += w
    if cur: rows.append(cur)
    brow, bw = [], 0
    for text in LEGEND_BADGES:
        w = font(NOTE).getlength(text) + 10 * S + 8 * S
        if brow and bw + w > W - MARGIN * 2:
            rows.append(brow); brow, bw = [], 0
        brow.append((text, "kw", False, True)); bw += w
    if brow: rows.append(brow)
    return rows

LROWS = legend_rows()
LEGEND_H = 18 * S + CHDR + 10 * S + len(LROWS) * (lh := 22 * S)
H = top + max(img_r.height, img_l.height) + 40 * S + 26 * S + LEGEND_H + 18 * S

canvas = Image.new("RGB", (W, H), C["page"])
d = ImageDraw.Draw(canvas)
d.text((MARGIN, 26 * S), "对局记录 · 改造前后模拟（同一段对局）", font=font(TITLE, True), fill="#e7e9df")
d.text((MARGIN, 26 * S + TITLE + 8 * S),
       "左：现在的 eventText() 输出    右：本方案目标输出（颜色 = docs/NEXT_BATTLE_LOG.md §6）",
       font=font(NOTE), fill=C["muted"])

cy = top - CHDR - 8 * S
d.text((MARGIN, cy), "现在：一行一事件、无名、无来源", font=font(CHDR, True), fill=C["muted"])
d.text((MARGIN + PW + GAP, cy), "改后：谁 → 对谁 → 多少 → 之后剩多少", font=font(CHDR, True), fill=C["green"])
canvas.paste(img_l, (MARGIN, top), img_l)
canvas.paste(img_r, (MARGIN + PW + GAP, top), img_r)

foot = top + max(img_r.height, img_l.height) + 14 * S
d.text((MARGIN, foot), "示例数据为构造：卡牌名 / 数值取自经典卡池已实现的卡；疲劳、亡语、圣盾、奥秘行用于展示着色分支。",
       font=font(NOTE), fill=C["note"])

ly = foot + 34 * S
d.text((MARGIN, ly), "颜色对照（同一套色值将落到 style.css 的 .tone-* 与关键词徽章上）",
       font=font(CHDR, True), fill="#e7e9df")
ly += CHDR + 12 * S
for row in LROWS:
    x = MARGIN
    for (text, color, bold, badge) in row:
        if badge:
            f = font(NOTE, False)
            w = f.getlength(text) + 6 * S
            d.rounded_rectangle([x, ly + 2 * S, x + w, ly + lh - 6 * S], radius=2 * S,
                                outline=C["kw"], fill=C["badgebg"], width=S)
            d.text((x + 3 * S, ly + 3 * S), text, font=f, fill=C["kw"])
            x += w + 8 * S
        else:
            f = font(BODY, bold)
            d.text((x, ly), text, font=f, fill=C[color])
            x += f.getlength(text) + 26 * S
    ly += lh

canvas.save("C:/Game/旧日炉石/artifacts/battle-log-mock.png", "PNG")
print("saved", canvas.size)
