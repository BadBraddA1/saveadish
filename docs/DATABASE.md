# Saveadish database

Saveadish keeps one SQLite file per server: `DATA_DIR/recipes.sqlite`. The default `DATA_DIR` is `./data`. On the family server it is `/opt/family-recipes/data`.

The server creates and migrates this file on startup. Family recipes, photos, passwords, and API keys are not stored in git.

## Files beside the database

| Path | What it holds |
| --- | --- |
| `recipes.sqlite` | Accounts, recipes, plans, grocery lists, imports, and settings |
| `photos/` | Recipe pictures |
| `imports/` | Import payloads and uploaded photos waiting to be read |
| `backups/` | Server backup files |

Copy the whole `DATA_DIR` to back up a server.

The nightly updater keeps its installed commit beside the app, not in `DATA_DIR`. A new self-host install uses `/opt/saveadish/update-state`.

## Tables

### users

| Column | Meaning |
| --- | --- |
| `id` | Account id |
| `username` | Sign-in name, stored lowercase |
| `display_name` | Name shown in the book |
| `password_hash` | Password hash. The plain password is not stored |
| `role` | `admin` or `member` |
| `disabled` | `1` when the account is turned off |
| `created_at` | When the account was created |

### sessions

| Column | Meaning |
| --- | --- |
| `token` | Login token |
| `user_id` | Account that owns the session |
| `created_at` | When the session started |
| `expires_at` | When the session ends. Sessions last 30 days |

### orgs

A family unit. One server can hold more than one family unit.

| Column | Meaning |
| --- | --- |
| `id` | Family unit id |
| `name` | Family unit name |
| `meals_per_day` | How many meals the week plan shows, from 1 to 4 |
| `created_at` | When the family unit was created |

### org_members

| Column | Meaning |
| --- | --- |
| `org_id` | Family unit |
| `user_id` | Account |
| `role` | Role inside that family unit |

### recipes

| Column | Meaning |
| --- | --- |
| `id` | Recipe id |
| `org_id` | Family unit that owns the recipe |
| `visibility` | `org`, `shared`, or `community` |
| `title` | Recipe title |
| `servings` | Servings text, such as `8 servings` |
| `servings_count` | Number used when scaling amounts |
| `servings_label` | Label beside that number |
| `prep_time`, `cook_time`, `total_time` | Time text |
| `notes` | Free notes |
| `source_url`, `source_name` | Where the recipe came from |
| `raw_import` | Original imported text |
| `photo_name` | File name in `photos/` |
| `created_by` | Account that saved the recipe |
| `created_at`, `updated_at` | Timestamps |

### ingredients

| Column | Meaning |
| --- | --- |
| `id` | Ingredient row id |
| `recipe_id` | Recipe |
| `position` | Order on the recipe |
| `text` | Display line |
| `amount`, `unit`, `item`, `prep` | Structured parts when the server could read them |
| `optional` | `1` when the ingredient is optional |
| `original` | Original line |

### steps

| Column | Meaning |
| --- | --- |
| `id` | Step row id |
| `recipe_id` | Recipe |
| `position` | Order on the recipe |
| `text` | Step text |
| `timer_minutes` | Optional cook timer |

### tags and recipe_tags

`tags` stores tag names. `recipe_tags` links a recipe to a tag.

### categories and recipe_categories

Each family unit starts with Meals, Appetizers, Sides, and Desserts. Meals is marked for meal planning. The others stay out of Fill empty days unless someone marks that category for meal planning.

| Column | Meaning |
| --- | --- |
| `categories.id` | Category id |
| `categories.org_id` | Family unit |
| `categories.name` | Category name |
| `categories.meal_plan` | `1` when recipes in this category can be planned as meals |
| `categories.sort_order` | Display order |
| `recipe_categories` | Links a recipe to a category |

### recipe_shares

When a recipe's `visibility` is `shared`, this table lists the other family units that can see it.

| Column | Meaning |
| --- | --- |
| `recipe_id` | Recipe |
| `org_id` | Family unit that can see it |

### meal_slots

The week plan.

| Column | Meaning |
| --- | --- |
| `org_id` | Family unit |
| `week_start` | Sunday of that week, `YYYY-MM-DD` |
| `day` | `0` Sunday through `6` Saturday |
| `slot` | Meal number that day, starting at `0` |
| `recipe_id` | Planned recipe, or empty |

### cooks

| Column | Meaning |
| --- | --- |
| `id` | Cook log id |
| `recipe_id` | Recipe |
| `user_id` | Who marked it cooked |
| `cooked_on` | Date cooked |
| `created_at` | When the mark was saved |

### grocery_items

One shared list per family unit. It is a shopping list, not a pantry.

| Column | Meaning |
| --- | --- |
| `id` | Item id |
| `org_id` | Family unit |
| `text` | Item name |
| `quantity` | How many |
| `store` | Store name. Empty means any store |
| `checked` | `1` when checked off |
| `source` | Where the item came from, such as a planned recipe |
| `created_by` | Account that added it |
| `created_at`, `updated_at` | Timestamps |

### imports

A link, pasted text, or photo becomes a draft here. The recipe is not saved until someone reviews it.

| Column | Meaning |
| --- | --- |
| `id` | Import id |
| `user_id` | Who started the import |
| `kind` | `url`, `text`, or `photo` |
| `status` | `queued`, `running`, `review`, `failed`, or `saved` |
| `progress` | Current step |
| `error` | Failure text |
| `draft_json` | Draft recipe |
| `created_at`, `updated_at` | Timestamps |

### invites

One-time setup links.

| Column | Meaning |
| --- | --- |
| `token` | Random invite token |
| `kind` | `join` or a sign-in invite |
| `display_name`, `username` | Person being invited |
| `user_id` | Existing account, for a sign-in invite |
| `org_id` | Family unit |
| `created_by` | Admin who created the invite |
| `created_at`, `expires_at` | Timestamps |
| `used_by` | Account that finished setup |

### settings

Server settings, stored as keys. Reader keys stay on the server and are not returned in full by the settings API.

Known keys include `ai_provider`, `gemini_key`, `gemini_model`, `openai_key`, `openai_model`, `anthropic_key`, `anthropic_model`, `local_url`, `local_model`, `custom_url`, `custom_key`, `custom_model`, `public_url`, `instagram_cookies`, `whisper_model`, and `categories_binned`.

## What the database does not hold

- The website build
- The server program
- Plain-text passwords
- Photos inside SQLite. Photos are files named by `recipes.photo_name`
