/** One comparable character: lower case, without accents. */
function fold(char: string): string {
  return char.normalize("NFD")[0].toLowerCase();
}

/** Where the first searched word starts a word of `text`, as in the search. */
function findHit(text: string[], query: string): [number, number] | null {
  const word = Array.from(query.trim().split(/\s+/)[0], fold);
  if (word.length === 0) return null;
  const folded = text.map(fold);
  for (let i = 0; i + word.length <= folded.length; i++) {
    const startsWord = i === 0 || !/[\p{L}\p{N}]/u.test(folded[i - 1]);
    if (startsWord && word.every((c, k) => folded[i + k] === c)) {
      return [i, i + word.length];
    }
  }
  return null;
}

/** `text` with the first match of the search in bold. */
export function Highlight({ text, query }: { text: string; query: string }) {
  const chars = Array.from(text);
  const hit = query.trim() ? findHit(chars, query) : null;
  if (!hit) return <>{text}</>;
  return (
    <>
      {chars.slice(0, hit[0]).join("")}
      <b className="hit">{chars.slice(hit[0], hit[1]).join("")}</b>
      {chars.slice(hit[1]).join("")}
    </>
  );
}
