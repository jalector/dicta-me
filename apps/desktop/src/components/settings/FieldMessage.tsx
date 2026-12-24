import type { SettingsField, SettingsView } from "../../viewmodels/useSettings";

/** Error del último cambio de `field`, junto a su control. */
export function FieldMessage({
  view,
  field,
}: {
  view: SettingsView;
  field: SettingsField;
}) {
  if (view.error?.field !== field) {
    return null;
  }
  return (
    <p className="settings-hint settings-error" role="alert">
      {view.error.message}
    </p>
  );
}
