# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Stack

delegated: Python server with a browser recipe book, plus one iPhone and Android app codebase. The approved plan chose this stack because recipe, video, and transcript tools are already Python, and the family needs store apps that accept a self-hosted server address.

## Users

Adin runs the home server. Parents, grandparents, and the rest of the family use the recipe box from a phone, often in a kitchen, to save a recipe and cook from it. Some of them are not technical. They need large type, a short path to add a recipe, and a server address that can be filled in from a QR code or invite link.

## Product Purpose

Keep the family's recipes on a server the family owns, so a cancelled app or a dead website does not take the recipes with it. Success is a family member pasting a link, reviewing the cleaned recipe, saving it, and later cooking from the phone with the screen kept awake if they want that.

## Positioning

A self-hosted family recipe box whose phone apps connect to a server address the family enters. Import reads websites, social links, photos, and pasted text, then always stops on a review screen before anything is saved.

## Operating Context

The server runs at home and is reached over HTTPS, the same way the family already opens the family cloud, without Tailscale. People add recipes from a phone share sheet or by pasting a link. Cooking happens at the counter, often with messy hands, so cook mode is a step-by-step walkthrough.

## Capabilities and Constraints

- Store title, photo, servings, times, ingredients, steps, notes, tags, and the original source.
- Import recipe websites from structured page data.
- Import TikTok, Instagram, YouTube, and Facebook by caption, transcript, and on-screen text.
- Import a recipe-card photo, a screenshot, or pasted text.
- Review before save.
- One login per family member, shared family recipe book.
- Google Gemini is the favorite AI reader. The install can also use a local model, OpenAI, Anthropic, or a custom compatible address. Keys stay on the server.
- The book records which recipes were cooked and when, plans the week's meals, fills empty days from recipes that have not been cooked lately, and still lets a person move a meal.
- Each family unit can keep one shared plain grocery list. People can type items, check them off, and optionally copy this week's planned meals onto the list. Pantry tracking and inventory stay out.
- Cook mode walks through one step at a time and keeps the screen on only when the cook turns that on.
- App Store and Play Store listing happens after the family has used the apps.
- Product name was not chosen. The working name in the interface is Family Recipes.

## Brand Commitments

No existing name, logo, or visual identity was provided.

## Evidence on Hand

No family recipes have been imported yet. Do not invent family recipes, testimonials, or a public recipe collection.

## Product Principles

- The recipe stays on the family server, including a saved copy of the photo and source.
- A person always reviews an import before it is saved.
- Adding a recipe stays short enough for parents and grandparents.
- Hard imports can fail, and the app says so and offers a photo or pasted text instead.
- Google's reader is the preferred cleanup path when a key is configured.

## Accessibility & Inclusion

Large type, high contrast, and a cook mode that does not depend on tiny controls. The screen stays awake during cooking only when the cook asks for it.
