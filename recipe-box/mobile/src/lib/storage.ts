import AsyncStorage from "@react-native-async-storage/async-storage";
import * as SecureStore from "expo-secure-store";

const SERVER_KEY = "familyRecipes.server";
const TOKEN_KEY = "familyRecipes.token";
const USER_KEY = "familyRecipes.user";

async function setSecure(key: string, value: string | null): Promise<void> {
  try {
    if (value == null) {
      await SecureStore.deleteItemAsync(key);
    } else {
      await SecureStore.setItemAsync(key, value);
    }
  } catch {
    if (value == null) {
      await AsyncStorage.removeItem(key);
    } else {
      await AsyncStorage.setItem(key, value);
    }
  }
}

async function getSecure(key: string): Promise<string | null> {
  try {
    const value = await SecureStore.getItemAsync(key);
    if (value != null) return value;
  } catch {
    // Fall through to AsyncStorage when SecureStore is unavailable.
  }
  return AsyncStorage.getItem(key);
}

export async function loadServer(): Promise<string> {
  return (await AsyncStorage.getItem(SERVER_KEY)) || "";
}

export async function saveServer(server: string): Promise<void> {
  if (!server) {
    await AsyncStorage.removeItem(SERVER_KEY);
    return;
  }
  await AsyncStorage.setItem(SERVER_KEY, server);
}

export async function loadToken(): Promise<string> {
  return (await getSecure(TOKEN_KEY)) || "";
}

export async function saveToken(token: string): Promise<void> {
  await setSecure(TOKEN_KEY, token || null);
}

export async function loadSavedUser(): Promise<string> {
  return (await AsyncStorage.getItem(USER_KEY)) || "";
}

export async function saveSavedUser(json: string): Promise<void> {
  if (!json) {
    await AsyncStorage.removeItem(USER_KEY);
    return;
  }
  await AsyncStorage.setItem(USER_KEY, json);
}

export async function clearLogin(): Promise<void> {
  await saveToken("");
  await saveSavedUser("");
}
