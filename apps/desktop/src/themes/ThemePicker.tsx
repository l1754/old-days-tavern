import { useLayoutEffect, useState } from "react";

const themes = {
  A: "胡桃木酒馆",
  B: "墨绿绒面",
  C: "星夜秘典",
  D: "木质酒馆与绿绒牌桌",
  E: "水墨山河",
  F: "黑金殿堂",
  G: "像素黄昏",
  H: "赤陶荒原",
  I: "月下秘境",
  J: "海盐晨光",
  K: "林间晨雾",
};
const storageKey = "old-days.theme.v1";

function readTheme() {
  try {
    const id = localStorage.getItem(storageKey);
    if (id && Object.hasOwn(themes, id)) return id;
  } catch {
    // Preferences can be unavailable in a restricted WebView.
  }
  return "D";
}

export function useTableTheme() {
  const [id, setId] = useState(readTheme);
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = id;
  }, [id]);

  return (
    <label>
      界面主题
      <select
        value={id}
        onChange={(event) => {
          const next = event.target.value;
          setId(next);
          try {
            localStorage.setItem(storageKey, next);
          } catch {
            // Keep the live selection even without persistent storage.
          }
        }}
      >
        {Object.entries(themes).map(([key, name]) => (
          <option key={key} value={key}>
            {key} · {name}
          </option>
        ))}
      </select>
    </label>
  );
}
