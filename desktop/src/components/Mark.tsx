/** The four strokes of 手 (Stroke Order), on its 16-cell grid, in writing order: the falling top stroke, the two
 * horizontals, the vertical with its hook: the mark's, and a subagent's avatar's (Subagents.tsx). The vertical crosses the
 * horizontals as in the character (review 16: beside them, as until desktop 0.1.174, it read as "≡ ]" at sidebar size). */
export const strokes = [
  "M10 3h1v1h-1v1H5V4h5z",
  "M4 7h8v1H4z",
  "M3 10h10v1H3z",
  "M7 4h1v9H5v-1h2z",
].map((d) => <path key={d} d={d} />);

export function Mark({ size = 20, motion = "still" }: { size?: number; motion?: "still" | "write" | "pulse" }) {
  return (
    <span aria-hidden="true" className={`tz-mark tz-mark-${motion} grid flex-none place-items-center rounded-[22%]`} style={{ width: size, height: size }}>
      <svg viewBox="0 0 16 16" width={size} height={size} fill="currentColor">
        {/* centred: the strokes span 3..13 of the grid both ways */}
        <g>
        {motion === "write" && <g className="tz-mark-guide">{strokes}</g>}
        <g className="tz-mark-strokes">{strokes}</g>
        </g>
      </svg>
    </span>
  );
}
