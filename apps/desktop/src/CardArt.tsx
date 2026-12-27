import type { CardDef } from "./types";
import { raceLabel, raceShortLabel } from "./cards";

type Race = NonNullable<CardDef["race"]>;

const common = {
  viewBox: "0 0 24 24",
  "aria-hidden": true,
  focusable: "false",
} as const;

function strokePath(d: string) {
  return <path d={d} />;
}

/** Watermark emblem: tribe for minions, type mark for spells and weapons. */
export function CardWatermark({
  kind,
  race,
}: {
  kind: CardDef["kind"];
  race?: CardDef["race"];
}) {
  if (kind === "Spell")
    return (
      <svg {...common}>
        <g transform="translate(0 0.7)">
          {strokePath(
            "M12 2.8l2.1 6.4 6.4 2.1-6.4 2.1L12 19.8l-2.1-6.4L3.5 11.3l6.4-2.1z",
          )}
          <circle cx="12" cy="11.3" r="2.6" />
        </g>
      </svg>
    );
  if (kind === "Weapon")
    return (
      <svg {...common}>
        <g transform="translate(0 0.2)">
          {strokePath("M12 2.8l2.5 4.4v7.3H9.5V7.2z")}
          {strokePath("M6.8 15.2h10.4")}
          {strokePath("M12 15.2v5.6")}
          {strokePath("M9.8 20.8h4.4")}
        </g>
      </svg>
    );
  if (race === "Beast")
    return (
      <svg {...common} className="filled">
        <g transform="translate(-0.2 -0.85)">
          <ellipse cx="7.4" cy="9.9" rx="1.7" ry="2.2" />
          <ellipse cx="10.6" cy="7.8" rx="1.7" ry="2.3" />
          <ellipse cx="13.9" cy="7.8" rx="1.7" ry="2.3" />
          <ellipse cx="17" cy="10" rx="1.7" ry="2.2" />
          <path d="M12 12.6c2.7 0 5 2.1 5 4.4 0 1.9-1.6 3.2-3.8 3.2-1 0-1.2-.4-1.2-.4s-.2.4-1.2.4c-2.2 0-3.8-1.3-3.8-3.2 0-2.3 2.3-4.4 5-4.4z" />
        </g>
      </svg>
    );
  if (race === "Murloc")
    return (
      <svg {...common}>
        <g transform="translate(0 1.8)">
          {strokePath(
            "M3.5 12c3.6-4.4 9-5.4 13-2.6l4-2.8-1.2 3.6 1.2 3.6-4-2.8c-4 2.8-9.4 1.8-13-2.6z",
          )}
          <circle cx="8.2" cy="10.6" r="0.9" className="dot" />
        </g>
      </svg>
    );
  if (race === "Pirate")
    return (
      <svg {...common}>
        <g transform="translate(0 0.35)">
          <circle cx="12" cy="5.6" r="1.7" />
          {strokePath("M12 7.4v11.2")}
          {strokePath("M8 10.6h8")}
          {strokePath("M5 14c0 3.2 3 5.4 7 5.4s7-2.2 7-5.4")}
          {strokePath("M5 14l-1.7-1.8")}
          {strokePath("M19 14l1.7-1.8")}
        </g>
      </svg>
    );
  if (race === "Dragon")
    return (
      <svg {...common}>
        <g transform="translate(-1 -3.1)">
          {strokePath(
            "M3.6 17.6c4.4-.8 7-3.8 8.4-8.2 2.2 1.2 3.2 3.2 3.2 5.4 2.2-2.6 4.6-4.2 7.2-4.8-1 3.2-1.6 6.2-4 8.2-2.6 2.2-6 3-10 2.4 2.2-1 3.6-2.4 4.6-4.4-3 2.2-6.2 3-9.4 1.4z",
          )}
        </g>
      </svg>
    );
  return (
    <svg {...common}>
      <circle cx="12" cy="12" r="9" />
      {strokePath("M12 6.4l4.4 5.6-4.4 5.6-4.4-5.6z")}
    </svg>
  );
}

export function RaceBadge({ race }: { race: Race }) {
  const label = raceLabel(race);
  return (
    <span
      className="card-race"
      data-race={race}
      title={`种族：${label}`}
      aria-label={`种族：${label}`}
    >
      {raceShortLabel(race)}
    </span>
  );
}
