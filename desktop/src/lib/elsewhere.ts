/** On another computer: Windows asks "//server/share" by itself, and signs in there with your name. (The program behind the
 * window refuses such a path as well: `on_this_computer`.) */
export const elsewhere = (path: string) => /^[\\/](?:[\\/]|\?\?)/.test(path);
