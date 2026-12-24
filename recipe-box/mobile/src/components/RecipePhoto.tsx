import { Image } from "expo-image";
import { StyleSheet, View } from "react-native";

import { photoSource } from "@/lib/api";
import { colors } from "@/lib/theme";

export function RecipePhoto({
  server,
  token,
  photoUrl,
  height = 240,
}: {
  server: string;
  token: string;
  photoUrl: string;
  height?: number;
}) {
  const source = photoSource(server, photoUrl, token);
  if (!source) return null;
  return (
    <View style={[styles.wrap, { height }]}>
      <Image source={source} style={styles.image} contentFit="cover" />
    </View>
  );
}

const styles = StyleSheet.create({
  wrap: {
    width: "100%",
    borderRadius: 16,
    overflow: "hidden",
    backgroundColor: colors.secondary,
    borderWidth: 2,
    borderColor: colors.line,
  },
  image: {
    width: "100%",
    height: "100%",
  },
});
