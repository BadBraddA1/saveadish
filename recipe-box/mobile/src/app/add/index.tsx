import * as ImagePicker from "expo-image-picker";
import { useRouter } from "expo-router";
import { useState } from "react";
import { Alert } from "react-native";

import { Body, Button, ErrorText, Field, Screen, Title } from "@/components/ui";
import { useSession } from "@/lib/session";

export default function AddRecipeScreen() {
  const router = useRouter();
  const session = useSession();
  const [url, setUrl] = useState("");
  const [text, setText] = useState("");
  const [error, setError] = useState("");

  const start = (pending: Parameters<typeof session.setPendingImport>[0]) => {
    session.setPendingImport(pending);
    router.push("/add/working");
  };

  const pickPhoto = async (fromCamera: boolean) => {
    setError("");
    const permission = fromCamera
      ? await ImagePicker.requestCameraPermissionsAsync()
      : await ImagePicker.requestMediaLibraryPermissionsAsync();
    if (!permission.granted) {
      Alert.alert("Permission needed", fromCamera ? "Allow the camera to photograph a recipe." : "Allow photos to choose a recipe picture.");
      return;
    }
    const result = fromCamera
      ? await ImagePicker.launchCameraAsync({ quality: 0.8 })
      : await ImagePicker.launchImageLibraryAsync({ mediaTypes: ["images"], quality: 0.8 });
    if (result.canceled || !result.assets[0]) return;
    const asset = result.assets[0];
    start({
      kind: "photo",
      uri: asset.uri,
      name: asset.fileName || "recipe.jpg",
      mimeType: asset.mimeType || "image/jpeg",
    });
  };

  return (
    <Screen>
      <Title>Add a recipe</Title>
      <Body>Paste a link, take or choose a photo, or paste the recipe text. You will review it before it is saved.</Body>
      <Field
        label="Recipe link"
        value={url}
        onChangeText={setUrl}
        autoCapitalize="none"
        autoCorrect={false}
        keyboardType="url"
        placeholder="https://"
      />
      <Button
        label="Read this link"
        onPress={() => {
          if (!url.trim()) {
            setError("Paste a recipe link first.");
            return;
          }
          start({ kind: "url", url: url.trim() });
        }}
      />
      <Button label="Take a photo" kind="secondary" onPress={() => pickPhoto(true)} />
      <Button label="Choose a photo" kind="secondary" onPress={() => pickPhoto(false)} />
      <Field
        label="Or paste recipe text"
        value={text}
        onChangeText={setText}
        multiline
        placeholder="Paste the recipe here"
      />
      <Button
        label="Read this text"
        kind="secondary"
        onPress={() => {
          if (!text.trim()) {
            setError("Paste the recipe text first.");
            return;
          }
          start({ kind: "text", text: text.trim() });
        }}
      />
      <ErrorText>{error}</ErrorText>
    </Screen>
  );
}
