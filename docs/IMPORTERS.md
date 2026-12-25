# Saveadish importers

Saveadish can start a recipe from a link, pasted text, or a photo. Every import stops on a review screen. Nothing is added to the book until someone saves that draft.

The website Add page offers Link, Photo, Paste, and Type. The native iPhone app uses the same server imports.

## What an import does

1. A signed-in person starts an import with `POST /api/imports`.
2. The server stores an `imports` row and queues the work.
3. The importer writes a draft: title, ingredients, steps, notes, source, and photo when it has one.
4. The person checks the draft and saves it with `POST /api/recipes`.
5. Saving with that import id marks the import `saved`.

`GET /api/imports/{id}` returns the status and draft. Status values are `queued`, `running`, `review`, `failed`, and `saved`.

## Link import

Send JSON:

```json
{ "url": "https://example.com/recipe" }
```

The server only opens public web addresses. Private and local addresses are refused.

If the link is a normal recipe page, Saveadish reads the page. It looks for a recipe card in the page when one is there. If the title, ingredients, or steps are missing, and a recipe reader is set, the reader tries to clean the draft.

If the link is a social video, Saveadish treats it as a video import. See below.

## Paste import

Send JSON:

```json
{ "text": "Tomato soup\n\nIngredients\n..." }
```

The server reads the pasted text into a draft. If a recipe reader is set, it can clean that draft. The source name is `Pasted text`.

## Photo import

Send a multipart form with a field named `photo`. JPEG, PNG, GIF, and WebP pictures are accepted. The upload limit is 20 MB.

The server saves the picture, then asks the recipe reader to read it when a reader is set. If no reader is set, the photo is still kept and the review screen asks the person to type what the photo says.

A photo import is not saved as a recipe until review is finished.

## Video links

These hosts are treated as social videos:

- YouTube and youtu.be
- Instagram
- TikTok
- Facebook, fb.watch, and fb.com

The server needs `yt-dlp` on its PATH. It reads the title, description, captions, and thumbnail. It does not need to download the video itself.

Social videos often leave amounts out. The draft warns the person to check every ingredient.

If `yt-dlp` is missing, the import fails and the person can paste the caption or add a screenshot.

Instagram and TikTok often block downloads. An admin can save Instagram cookies in server settings. Those cookies stay on the server.

## Recipe reader

The reader is optional. It can clean a messy draft or read a photo. The provider is a server setting:

| Provider | What it needs |
| --- | --- |
| `gemini` | A Gemini API key. This is the default provider |
| `openai` | An OpenAI API key |
| `anthropic` | An Anthropic API key |
| `local` | A local model address and model name |
| `custom` | A custom address, key, and model name |
| `none` | No reader |

Keys are stored in the server settings table. The settings API reports whether a key is set. It does not send the key back.

The reader is told to keep amounts that are actually present, and not to invent missing amounts or ingredients.

## Review and save

The draft can include warnings. A person can edit the title, ingredients, steps, and other fields before saving.

Saving the reviewed draft creates the recipe. The import photo stays with the recipe when the draft has a `photo_name`.

## What importers do not do

- They do not save a recipe without review
- They do not open private network addresses
- They do not import a Cooklist account. Cooklist has no public export for that
- They do not replace the family book with someone else's data
