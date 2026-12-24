# Saveadish API

Same contract as the current Python server, with structured recipe fields added.

Auth: `Authorization: Bearer <token>` or `rb_session` cookie.

Errors: `{"detail":"message"}`.

## Recipe object

```json
{
  "id": 1,
  "title": "",
  "servings": "8",
  "servings_count": 8,
  "servings_label": "servings",
  "prep_time": "",
  "cook_time": "",
  "total_time": "",
  "notes": "",
  "source_url": "",
  "source_name": "",
  "raw_import": "",
  "photo_name": "",
  "photo_url": "/api/photos/....jpg",
  "ingredients": [
    {
      "amount": "24",
      "unit": "oz",
      "item": "evaporated milk",
      "prep": "",
      "optional": false,
      "original": "24 oz evaporated milk"
    }
  ],
  "steps": [
    {"text": "Bake uncovered for 45 min", "timer_minutes": 45}
  ],
  "tags": [],
  "categories": [{"id": 1, "org_id": 1, "name": "Meals", "meal_plan": true, "sort_order": 0}],
  "meal_plan": true,
  "last_cooked": "",
  "days_since_cooked": null
}
```

Keep the existing endpoints from `recipe-box/API.md`. Accept either structured ingredients/steps or the old string arrays on write. Always return structured ingredients/steps on read. Also return `ingredient_lines` and `step_lines` as display strings for older clients.

`GET /api/recipes/{id}?servings=8` returns a scaled copy. Scaling does not save.
