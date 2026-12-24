import { type ReactNode } from "react";
import {
  ActivityIndicator,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
  type TextInputProps,
  type ViewStyle,
} from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

import { colors, fonts, tap, type } from "@/lib/theme";

export function Screen({
  children,
  scroll = true,
  style,
}: {
  children: ReactNode;
  scroll?: boolean;
  style?: ViewStyle;
}) {
  const content = scroll ? (
    <ScrollView
      contentContainerStyle={[styles.scroll, style]}
      keyboardShouldPersistTaps="handled"
    >
      {children}
    </ScrollView>
  ) : (
    <View style={[styles.fill, style]}>{children}</View>
  );
  return (
    <SafeAreaView style={styles.safe} edges={["top", "left", "right"]}>
      {content}
    </SafeAreaView>
  );
}

export function Title({ children }: { children: ReactNode }) {
  return <Text style={styles.title}>{children}</Text>;
}

export function Heading({ children }: { children: ReactNode }) {
  return <Text style={styles.heading}>{children}</Text>;
}

export function Body({ children }: { children: ReactNode }) {
  return <Text style={styles.body}>{children}</Text>;
}

export function Muted({ children }: { children: ReactNode }) {
  return <Text style={styles.muted}>{children}</Text>;
}

export function ErrorText({ children }: { children: ReactNode }) {
  if (!children) return null;
  return <Text style={styles.error}>{children}</Text>;
}

export function Field({
  label,
  ...props
}: TextInputProps & { label: string }) {
  return (
    <View style={styles.field}>
      <Text style={styles.label}>{label}</Text>
      <TextInput
        placeholderTextColor="#6B6256"
        {...props}
        style={[styles.input, props.multiline ? styles.multiline : null, props.style]}
      />
    </View>
  );
}

export function Button({
  label,
  onPress,
  kind = "primary",
  disabled,
}: {
  label: string;
  onPress: () => void;
  kind?: "primary" | "secondary" | "danger";
  disabled?: boolean;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      disabled={disabled}
      onPress={onPress}
      style={({ pressed }) => [
        styles.button,
        kind === "primary" ? styles.primary : null,
        kind === "secondary" ? styles.secondary : null,
        kind === "danger" ? styles.danger : null,
        pressed ? styles.pressed : null,
        disabled ? styles.disabled : null,
      ]}
    >
      <Text
        style={[
          styles.buttonLabel,
          kind === "secondary" ? styles.secondaryLabel : null,
        ]}
      >
        {label}
      </Text>
    </Pressable>
  );
}

export function Chip({
  label,
  selected,
  onPress,
}: {
  label: string;
  selected?: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      onPress={onPress}
      style={[styles.chip, selected ? styles.chipOn : null]}
    >
      <Text style={[styles.chipLabel, selected ? styles.chipLabelOn : null]}>{label}</Text>
    </Pressable>
  );
}

export function Loading({ label = "Loading…" }: { label?: string }) {
  return (
    <View style={styles.loading}>
      <ActivityIndicator size="large" color={colors.primary} />
      <Text style={styles.body}>{label}</Text>
    </View>
  );
}

const styles = StyleSheet.create({
  safe: {
    flex: 1,
    backgroundColor: colors.bg,
  },
  fill: {
    flex: 1,
    padding: 20,
  },
  scroll: {
    padding: 20,
    paddingBottom: 48,
    gap: 16,
  },
  title: {
    fontFamily: fonts.bold,
    fontSize: type.title,
    color: colors.text,
    lineHeight: 40,
  },
  heading: {
    fontFamily: fonts.bold,
    fontSize: type.heading,
    color: colors.text,
    lineHeight: 34,
  },
  body: {
    fontFamily: fonts.regular,
    fontSize: type.body,
    color: colors.text,
    lineHeight: 30,
  },
  muted: {
    fontFamily: fonts.regular,
    fontSize: type.small,
    color: colors.muted,
    lineHeight: 26,
  },
  error: {
    fontFamily: fonts.bold,
    fontSize: type.body,
    color: colors.danger,
    backgroundColor: colors.dangerBg,
    padding: 12,
    borderRadius: 12,
    overflow: "hidden",
  },
  field: {
    gap: 8,
  },
  label: {
    fontFamily: fonts.bold,
    fontSize: type.body,
    color: colors.text,
  },
  input: {
    minHeight: tap.minHeight,
    borderWidth: 2,
    borderColor: colors.line,
    borderRadius: tap.radius,
    paddingHorizontal: 14,
    paddingVertical: 12,
    fontFamily: fonts.regular,
    fontSize: type.body,
    color: colors.text,
    backgroundColor: colors.card,
  },
  multiline: {
    minHeight: 140,
    textAlignVertical: "top",
  },
  button: {
    minHeight: tap.minHeight,
    borderRadius: tap.radius,
    alignItems: "center",
    justifyContent: "center",
    paddingHorizontal: 16,
    paddingVertical: 12,
  },
  primary: {
    backgroundColor: colors.primary,
  },
  secondary: {
    backgroundColor: colors.secondary,
    borderWidth: 2,
    borderColor: colors.line,
  },
  danger: {
    backgroundColor: colors.danger,
  },
  pressed: {
    opacity: 0.85,
  },
  disabled: {
    opacity: 0.5,
  },
  buttonLabel: {
    fontFamily: fonts.bold,
    fontSize: type.button,
    color: colors.primaryText,
    textAlign: "center",
  },
  secondaryLabel: {
    color: colors.text,
  },
  chip: {
    minHeight: 48,
    paddingHorizontal: 16,
    borderRadius: 24,
    borderWidth: 2,
    borderColor: colors.line,
    backgroundColor: colors.chip,
    alignItems: "center",
    justifyContent: "center",
  },
  chipOn: {
    backgroundColor: colors.chipOn,
  },
  chipLabel: {
    fontFamily: fonts.bold,
    fontSize: type.small,
    color: colors.text,
  },
  chipLabelOn: {
    color: colors.primaryText,
  },
  loading: {
    flex: 1,
    alignItems: "center",
    justifyContent: "center",
    gap: 16,
    padding: 24,
    backgroundColor: colors.bg,
  },
});
