# Family Recipes API

The web book and the phone apps use this same server. Send `Authorization: Bearer <token>` from the phone. The browser may use the `rb_session` cookie set at login.

Errors are JSON: `{"detail": "message"}`.

## Session

- `GET /api/health` → `{ok, name}`
- `GET /api/setup` → `{needed}`
- `POST /api/setup` `{username, display_name, password}` → `{user, token}` first admin only
- `POST /api/login` `{username, password}` → `{user, token}`
- `POST /api/logout`
- `GET /api/me` → `{user}`
- `user` is `{id, username, display_name, role}` and `role` is `admin` or `member`

## Recipes

Recipe object:

```json
{
  "id": 1,
  "title": "",
  "servings": "",
  "prep_time": "",
  "cook_time": "",
  "total_time": "",
  "notes": "",
  "source_url": "",
  "source_name": "",
  "raw_import": "",
  "photo_name": "",
  "photo_url": "/api/photos/....jpg",
  "ingredients": [""],
  "steps": [""],
  "tags": [""]
}
```

- `GET /api/recipes?q=&tag=` → `{recipes, tags}`
- `POST /api/recipes` recipe fields, optional `import_id` → `{recipe}`
- `GET /api/recipes/{id}` → `{recipe}`
- `PUT /api/recipes/{id}` → `{recipe}`
- `DELETE /api/recipes/{id}`
- `GET /api/photos/{name}` image, auth required
- `GET /api/recipes/{id}/print` printable HTML
- `GET /api/export.json`
- Recipe objects include `last_cooked` and `days_since_cooked`.
- `POST /api/recipes/{id}/cooked` optional `{cooked_on}` records that the family cooked it.

## Meal plan

The week starts on Sunday.

- `GET /api/plan?week=YYYY-MM-DD` → `{plan}` with seven days and suggestions for recipes not cooked in 3 weeks
- `PUT /api/plan/slot` `{week_start, day, recipe_id}` places or clears a day. `day` is 0 for Sunday.
- `POST /api/plan/move` `{week_start, from_day, to_day}` moves a meal and swaps if the other day is taken
- `POST /api/plan/auto` `{week_start}` fills only the empty days, oldest-cooked first

## Imports

Always review before save. Poll until `status` is `review` or `failed`.

- `POST /api/imports` JSON `{url}` or `{text}`, or multipart `photo` → `{import}`
- `GET /api/imports/{id}` → `{import}`
- import: `{id, kind, status, progress, error, draft}`
- `status`: `queued`, `running`, `review`, `failed`, `saved`
- `draft` uses the recipe fields plus `warnings` and `photo_url`
- Save with `POST /api/recipes` and the edited draft plus `import_id`

## Admin

- `GET /api/users`
- `POST /api/users` `{username, display_name, password, role}`
- `POST /api/invites` → `{token, link, server}`
- `GET /api/invites/{token}`
- `POST /api/invites/{token}` `{username, display_name, password}` → `{user, token}`
- `GET /api/settings` reader status, never returns raw keys
- `PUT /api/settings` may set `ai_provider` (`gemini`, `openai`, `anthropic`, `local`, `custom`, `none`), keys, models, `public_url`, `instagram_cookies`
- Google Gemini is the favorite reader. Default model `gemini-3.8-flash`.
- `GET /api/imports` recent imports
- `GET /api/backup.zip`
