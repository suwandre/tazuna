/** On another computer: Windows asks "//server/share" by itself, and signs in there with your name. (The program behind the
 * window refuses such a path as well: `on_this_computer`.) */
export const elsewhere = (path: string) => /^[\\/](?:[\\/]|\?\?)/.test(path);

/** A file that is a sound, by its name (the shell reads the same: `sound_data`). */
export const SOUND = /\.(?:mp3|wav|ogg|oga|opus|m4a|aac|flac|weba|aiff?)$/i;
