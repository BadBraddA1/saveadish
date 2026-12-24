# Saveadish setup

The recipe box is at https://saveadish.bradd.us. The older address https://familyrecipes.bradd.us redirects there.

The older sheet site at https://recipes.bradd.us is still up. The new recipe box is a separate address so that sheet stays where it is.

## Open it

1. On a phone or computer, open https://saveadish.bradd.us.
2. Sign in with your recipe username and password. Adin has those in the private account file, not on this page.
3. The phone apps use the same address. Enter `https://saveadish.bradd.us`, then sign in.

Until the phone apps are in the stores, the website works in the phone browser. Add to the home screen if you want it to open like an app.

## Use it

- Recipes holds the family book.
- This week plans Sunday through Saturday. Fill empty days, then move a meal earlier or later.
- We cooked this records the day, so the book can say you have not cooked something in a few weeks.
- Add recipe takes a link, a photo, or pasted text. Nothing is saved until the review screen.
- Cook walks through one step at a time. Keep screen on stays off until the cook turns it on.

## Server

The server runs on the recipes VM at 10.0.0.69. Recipes, photos, and the meal plan live in `/opt/family-recipes/data`. That folder is the backup.

While testing, run `python3 recipe-box/scripts/watch-deploy.py` from the workspace. It redeploys the live server whenever the recipe server or web files change.

Google Gemini is the preferred recipe reader, and the key stays on the server.
