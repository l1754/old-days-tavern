import type { ReactNode } from "react";
function Engraving({ children }: { children: ReactNode }) {
  return (
    <svg
      viewBox="0 0 64 64"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.3"
      strokeLinejoin="round"
      strokeLinecap="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}
export function Crest({ index }: { index: number }) {
  if (index === 1)
    return (
      <Engraving>
        <path
          d="M32 4v11M5 22l12 7M59 22l-12 7M12 9l10 10M52 9 42 19M11 8q21 13 42 0M5 22q11-1 7-13M59 22q-11-1-7-13"
          opacity=".55"
        />
        <path d="M18 33Q13 17 32 17T46 33l1 6-8 4-1 9-6 5-6-5-1-9-8-4zM13 32l-5 9 2 11 9-7M51 32l5 9-2 11-9-7" />
        <path
          fill="currentColor"
          d="m21 30 8 3-4 4-3-2zm22 0-8 3 4 4 3-2zM32 38l2 4h-4z"
        />
        <path d="M30 47v6m4-6v6M5 49l-1-9 8-14m47 23 1-9-8-14" />
      </Engraving>
    );
  if (index === 2)
    return (
      <Engraving>
        {Array.from({ length: 8 }, (_, i) => (
          <path
            key={i}
            transform={"rotate(" + 45 * i + " 32 32)"}
            d="M23.6 11.7 27 10l1-6h8l1 6 3.4 1.7"
          />
        ))}
        <circle cx="32" cy="32" r="16.5" />
        <path d="M35 19 22 34h9l-2 11 13-16h-9z" fill="currentColor" />
      </Engraving>
    );
  return (
    <Engraving>
      <path d="M32 4q10 9 23 9v16Q53 47 32 60 11 47 9 29V13Q22 13 32 4Z" />
      <path
        d="M32 10q9 7 18 7v12Q48 44 32 54 16 44 14 29V17q9 0 18-7Z"
        opacity=".55"
      />
      <path d="m32 17 4 11 9 3-9 3-4 11-4-11-9-3 9-3Z" fill="currentColor" />
    </Engraving>
  );
}
export function Swords() {
  return (
    <Engraving>
      {[false, true].map((flip, i) => (
        <g key={i} transform={flip ? "translate(64 0) scale(-1 1)" : ""}>
          <path d="M12 8l10 5 23 27-5 5-27-26z" fill="#1a3028" />
          <path d="M35 48l14-14m-6 9 9 9" />
          <circle cx="54" cy="54" r="3" fill="currentColor" />
        </g>
      ))}
    </Engraving>
  );
}
export function Lantern() {
  return (
    <svg viewBox="0 0 120 230" aria-hidden="true" className="tavern-lamp">
      <g fill="#19221c" stroke="#b69958" strokeWidth="2" strokeLinejoin="round">
        <path d="M60 0v68M55 13h10m-10 22h10m-10 22h10" />
        <circle cx="60" cy="75" r="7" />
        <path d="M24 112 60 82l36 30-10 60-26 22-26-22z" />
        <path fill="#c28a3d" d="M29 117h62l-9 50H38Z" />
        <path d="M42 117h36l-5 50H47Z" fill="#ffda85" />
        <path
          d="M60 92 45 111h30zM24 112h72M35 172h50M60 194v10M38 118l22 25 22-25m-41 47 19-22 19 22"
          fill="none"
        />
        <path d="m60 134 6 9-6 9-6-9zM60 202l4 6-4 6-4-6Z" fill="#ffefb5" />
      </g>
    </svg>
  );
}
