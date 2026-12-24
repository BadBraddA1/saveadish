import { CameraView, useCameraPermissions } from "expo-camera";
import { useRouter } from "expo-router";
import { useState } from "react";
import { StyleSheet, View } from "react-native";

import { Body, Button, ErrorText, Screen, Title } from "@/components/ui";
import { useSession } from "@/lib/session";
import { colors } from "@/lib/theme";

export default function ScanScreen() {
  const router = useRouter();
  const session = useSession();
  const [permission, requestPermission] = useCameraPermissions();
  const [scanned, setScanned] = useState(false);
  const [error, setError] = useState("");

  const onScan = async (data: string) => {
    if (scanned) return;
    setScanned(true);
    setError("");
    try {
      const parsed = await session.applyConnection(data);
      if (parsed.inviteToken) {
        router.replace("/join");
      } else if (session.user) {
        router.replace("/recipes");
      } else {
        router.replace("/login");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "That QR code was not a family invite.");
      setScanned(false);
    }
  };

  if (!permission) {
    return (
      <Screen>
        <Title>Scan invite</Title>
        <Body>Checking camera permission…</Body>
      </Screen>
    );
  }

  if (!permission.granted) {
    return (
      <Screen>
        <Title>Scan invite</Title>
        <Body>The camera is needed to scan the family invite QR code. You can also paste the invite link.</Body>
        <Button label="Allow camera" onPress={() => requestPermission()} />
        <Button label="Paste invite instead" kind="secondary" onPress={() => router.back()} />
      </Screen>
    );
  }

  return (
    <Screen scroll={false}>
      <Title>Scan invite</Title>
      <Body>Point the camera at the family invite QR code.</Body>
      <View style={styles.cameraWrap}>
        <CameraView
          style={styles.camera}
          facing="back"
          barcodeScannerSettings={{ barcodeTypes: ["qr"] }}
          onBarcodeScanned={scanned ? undefined : ({ data }) => onScan(data)}
        />
      </View>
      <ErrorText>{error}</ErrorText>
      <Button label="Cancel" kind="secondary" onPress={() => router.back()} />
    </Screen>
  );
}

const styles = StyleSheet.create({
  cameraWrap: {
    flex: 1,
    minHeight: 320,
    borderRadius: 16,
    overflow: "hidden",
    borderWidth: 2,
    borderColor: colors.line,
    marginVertical: 16,
  },
  camera: {
    flex: 1,
  },
});
