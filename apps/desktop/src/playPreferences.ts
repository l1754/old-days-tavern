import type { SavedDeckView } from "./types";

const key = "old-days.play.v1";
export const styles = ["快攻", "中速", "控制", "组合技", "铺场"] as const;
type Style = (typeof styles)[number];
// Editorial tags for the included historical references only. Never
// guess the strategy of a player's custom deck from its name.
const tags: Record<Style, string[]> = {
  快攻: "打脸猎 神恩骑 打脸战 送葬打脸猎 亡语神恩骑 武器战 T7猎 机械萨 机械战".split(
    " ",
  ),
  中速: "中速猎 随从法 随从贼 中速萨 亡语中速猎 奥秘法 亡语随从贼 亡语中速萨 机械法 中速骑 机械牧 机械贼 机械德 假死猎 零件法 疾跑贼".split(
    " ",
  ),
  控制: "城墙德 冰法 奶骑 环牧 手牌术 土豪战 淤泥城墙德 科学家冰法 嘲讽奶骑 亡语环牧 淤泥手牌术 死亡之咬土豪战 控制环牧 控制萨 控制奶骑 九四牧".split(
    " ",
  ),
  组合技:
    "咆哮德 心火牧 奇迹贼 影子咆哮德 死亡领主心火牧 蓝龙奇迹贼 双咆哮德 刀油贼".split(
      " ",
    ),
  铺场: "嗜血萨 动物园 铺场嗜血萨 亡语动物园 小鬼动物园 恶魔园".split(" "),
};
export function styleOf(deck: { id: string; name: string }) {
  return deck.id.startsWith("builtin-")
    ? styles.find((t) => tags[t].includes(deck.name))
    : undefined;
}
type Last = {
  id: string;
  release: string;
  opponent: string;
  opponentId: string;
};
type Preferences = { last?: Last; recent: string[]; stars: string[] };
export function preferences(): Preferences {
  try {
    const data = JSON.parse(localStorage.getItem(key) ?? "{}");
    const ids = (value: unknown) =>
      Array.isArray(value)
        ? value.filter((v): v is string => typeof v === "string")
        : [];
    const last = data.last;
    return {
      stars: ids(data.stars),
      recent: ids(data.recent),
      last:
        last &&
        [last.id, last.release, last.opponent, last.opponentId].every(
          (v) => typeof v === "string",
        )
          ? last
          : undefined,
    };
  } catch {
    return { stars: [], recent: [] };
  }
}
function save(prefs: Preferences) {
  try {
    localStorage.setItem(key, JSON.stringify(prefs));
    return true;
  } catch {
    return false;
  }
}
export function toggleStar(id: string) {
  const p = preferences();
  p.stars = p.stars.includes(id)
    ? p.stars.filter((v) => v !== id)
    : [id, ...p.stars];
  return save(p) ? p.stars : null;
}
export function rememberMatch(
  deck: SavedDeckView,
  opponent: string,
  opponentId: string,
) {
  const p = preferences();
  p.last = { id: deck.id, release: deck.release_id, opponent, opponentId };
  p.recent = [deck.id, ...p.recent.filter((id) => id !== deck.id)].slice(0, 10);
  return save(p);
}
