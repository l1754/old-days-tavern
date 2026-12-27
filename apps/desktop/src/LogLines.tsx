import { CardTip } from "./CardTip";
import type { CardDef } from "./types";
import { displayCardText } from "./cardText";
import { useState, useMemo, useRef, useLayoutEffect } from "react";
import type { LogGroup, LogLine, Segment } from "./logText";

/** One rendered log line: the kind picks turn/detail/death decoration. */
const lineClass = (line: LogLine) =>
  [
    "log-entry",
    line.kind === "turn" ? "turn-entry" : "",
    line.kind === "detail" ? "log-detail" : "",
    line.kind === "death" ? "log-death" : "",
  ]
    .filter(Boolean)
    .join(" ");
/** Tones are pure class names, so the palette stays in style.css. */
const segmentClass = (segment: Segment) => {
  const names = [
    segment.tone ? `tone-${segment.tone}` : "",
    segment.badge ? "log-badge" : "",
  ].filter(Boolean);
  return names.length > 0 ? names.join(" ") : undefined;
};

/**
 * Renders already-rendered log groups. Both the live sidebar and the replay
 * panel draw from this component, so the wording, the indentation and the
 * `.tone-*` palette stay identical in the two places.
 */
export function LogLines({ groups }: { groups: LogGroup[] }) {
  return (
    <>
      {groups.flatMap((group) =>
        group.lines.map((line, index) => (
          <div key={`${group.key}:${index}`} className={lineClass(line)}>
            {line.segments.map((segment, position) => (
              <span key={position} className={segmentClass(segment)}>
                {segment.text}
              </span>
            ))}
          </div>
        )),
      )}
    </>
  );
}

/** Live matches follow the tail until the reader scrolls up. The replay
 * panel owns its own position and uses LogLines directly. */
export function LiveLog({
  groups,
  open,
  cards,
}: {
  groups: LogGroup[];
  open: boolean;
  cards?: Map<string, CardDef>;
}) {
  const [tip, setTip] = useState<{ id: string; left: number; top: number }>();
  const names = useMemo(() => {
    const ids = new Map<string, string | null>();
    for (const c of cards?.values() ?? []) {
      const name = displayCardText(c.name);
      ids.set(name, ids.has(name) ? null : c.id);
    }
    return ids;
  }, [cards]);
  const box = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const position = useRef(0);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || !open) return;
    const follow = () => {
      if (following.current && el.clientHeight) el.scrollTop = el.scrollHeight;
    };
    if (!following.current) el.scrollTop = position.current;
    follow();
    const resize = new ResizeObserver(follow);
    resize.observe(el);
    resize.observe(el.firstElementChild!);
    return () => resize.disconnect();
  }, [open]);
  useLayoutEffect(() => {
    const el = box.current;
    if (open && el && following.current) el.scrollTop = el.scrollHeight;
  }, [groups, open]);
  return (
    <div
      className="event-log live-log"
      ref={box}
      onMouseLeave={() => setTip(undefined)}
      onMouseOver={(e) => {
        const span = (e.target as Element).closest(".tone-card");
        const id = span && names.get(span.textContent ?? "");
        if (!id || !span) {
          setTip(undefined);
          return;
        }
        const r = span.getBoundingClientRect();
        setTip({
          id,
          left: Math.max(8, e.currentTarget.getBoundingClientRect().left - 304),
          top: Math.max(8, Math.min(window.innerHeight - 240, r.top - 45)),
        });
      }}
      onScroll={(e) => {
        setTip(undefined);
        const el = e.currentTarget;
        if (!open || !el.clientHeight) return;
        position.current = el.scrollTop;
        following.current =
          el.scrollHeight - el.clientHeight - el.scrollTop <= 3;
      }}
    >
      <div>
        <LogLines groups={groups} />
        {tip && cards && open && <CardTip tip={tip} cards={cards} />}
      </div>
    </div>
  );
}
