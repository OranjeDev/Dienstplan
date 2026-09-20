import { useState } from "react";
import "./EmployeeManagement.css";

export type ShiftProfile =
  | "Alle Dienste"
  | "Nur Früh"
  | "Nur Spät"
  | "Nur Nacht"
  | "Früh + Spät"
  | "Früh + Nacht"
  | "Spät + Nacht"
  | "Individuell";

export type ContractType =
  | "Vollzeit"
  | "Teilzeit"
  | "Minijob"
  | "Aushilfe"
  | "Sonstige";

export type Employee = {
  id: string;
  firstName: string;
  lastName: string;
  personnelNumber: string;
  active: boolean;
  shiftProfile: ShiftProfile;
  individualShifts: {
    early: boolean;
    late: boolean;
    night: boolean;
  };
  weeklyHours: number;
  contractType: ContractType;
  note: string;
};

type Props = {
  employees: Employee[];
  onAdd: (employee: Employee) => void;
  onUpdate: (employee: Employee) => void;
  onDelete: (id: string) => void;
  onBack: () => void;
};

const profiles: ShiftProfile[] = [
  "Alle Dienste",
  "Nur Früh",
  "Nur Spät",
  "Nur Nacht",
  "Früh + Spät",
  "Früh + Nacht",
  "Spät + Nacht",
  "Individuell",
];

const contractTypes: ContractType[] = [
  "Vollzeit",
  "Teilzeit",
  "Minijob",
  "Aushilfe",
  "Sonstige",
];

const emptyForm = {
  firstName: "",
  lastName: "",
  personnelNumber: "",
  active: true,
  shiftProfile: "Alle Dienste" as ShiftProfile,
  individualShifts: {
    early: true,
    late: true,
    night: true,
  },
  weeklyHours: 40,
  contractType: "Vollzeit" as ContractType,
  note: "",
};

function EmployeeManagement({
  employees,
  onAdd,
  onUpdate,
  onDelete,
  onBack,
}: Props) {
  const [search, setSearch] = useState("");
  const [editing, setEditing] = useState<Employee | null>(null);
  const [form, setForm] = useState(emptyForm);

  const filteredEmployees = employees.filter((employee) => {
    const value = `${employee.firstName} ${employee.lastName} ${employee.personnelNumber}`.toLowerCase();
    return value.includes(search.toLowerCase());
  });

  function openNew() {
    setEditing(null);
    setForm({
      ...emptyForm,
      individualShifts: { ...emptyForm.individualShifts },
    });
  }

  function openEdit(employee: Employee) {
    setEditing(employee);
    setForm({
      firstName: employee.firstName,
      lastName: employee.lastName,
      personnelNumber: employee.personnelNumber,
      active: employee.active,
      shiftProfile: employee.shiftProfile,
      individualShifts: { ...employee.individualShifts },
      weeklyHours: employee.weeklyHours,
      contractType: employee.contractType,
      note: employee.note,
    });
  }

  function save() {
    if (!form.firstName.trim() || !form.lastName.trim()) {
      return;
    }

    const data = {
      ...form,
      firstName: form.firstName.trim(),
      lastName: form.lastName.trim(),
      personnelNumber: form.personnelNumber.trim(),
      note: form.note.trim(),
      weeklyHours: Number.isFinite(form.weeklyHours)
        ? Math.max(0, form.weeklyHours)
        : 0,
      individualShifts: { ...form.individualShifts },
    };

    if (editing) {
      onUpdate({
        ...editing,
        ...data,
      });
    } else {
      onAdd({
        id: crypto.randomUUID(),
        ...data,
      });
    }

    setEditing(null);
    setForm({
      ...emptyForm,
      individualShifts: { ...emptyForm.individualShifts },
    });
  }

  return (
    <main className="employee-page">
      <div className="employee-page-header">
        <div>
          <span className="eyebrow">PERSONALVERWALTUNG</span>
          <h1>Mitarbeiter</h1>
          <p>
            Stammdaten, Dienstprofile und Beschäftigungsdaten verwalten.
          </p>
        </div>

        <div className="employee-page-actions">
          <button className="secondary-button" onClick={onBack}>
            ← Dienstplan
          </button>
          <button className="primary-button" onClick={openNew}>
            ＋ Mitarbeiter
          </button>
        </div>
      </div>

      <div className="employee-layout">
        <section className="employee-list-card">
          <div className="list-toolbar">
            <div>
              <strong>{employees.length}</strong>
              <span>Mitarbeiter</span>
            </div>
            <input
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              placeholder="Mitarbeiter suchen ..."
            />
          </div>

          {filteredEmployees.length === 0 ? (
            <div className="employee-empty">
              <div className="empty-icon">👤</div>
              <h2>
                {employees.length === 0
                  ? "Noch keine Mitarbeiter"
                  : "Keine Treffer"}
              </h2>
              <p>
                {employees.length === 0
                  ? "Füge den ersten Mitarbeiter hinzu."
                  : "Passe deine Suche an."}
              </p>
              {employees.length === 0 && (
                <button className="primary-button" onClick={openNew}>
                  ＋ Mitarbeiter hinzufügen
                </button>
              )}
            </div>
          ) : (
            <div className="employee-table">
              <div className="employee-table-head">
                <span>Name</span>
                <span>Personal-Nr.</span>
                <span>Dienstprofil</span>
                <span>Stunden</span>
                <span>Status</span>
                <span />
              </div>

              {filteredEmployees.map((employee) => (
                <div className="employee-table-row" key={employee.id}>
                  <div className="employee-name">
                    <span className="employee-avatar">
                      {employee.firstName.charAt(0)}
                      {employee.lastName.charAt(0)}
                    </span>
                    <div>
                      <strong>
                        {employee.lastName}, {employee.firstName}
                      </strong>
                      <small>{employee.id}</small>
                    </div>
                  </div>

                  <span>{employee.personnelNumber || "—"}</span>
                  <span>{employee.shiftProfile}</span>
                  <span>{employee.weeklyHours} h</span>
                  <span>
                    <span
                      className={`active-badge ${
                        employee.active ? "active" : "inactive"
                      }`}
                    >
                      {employee.active ? "Aktiv" : "Inaktiv"}
                    </span>
                  </span>

                  <div className="row-actions">
                    <button onClick={() => openEdit(employee)}>
                      Bearbeiten
                    </button>
                    <button
                      className="danger"
                      onClick={() => onDelete(employee.id)}
                    >
                      Löschen
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        <aside className="employee-form-card">
          <div className="form-heading">
            <span className="eyebrow">
              {editing ? "BEARBEITEN" : "NEU ANLEGEN"}
            </span>
            <h2>
              {editing
                ? "Mitarbeiter bearbeiten"
                : "Mitarbeiter hinzufügen"}
            </h2>
          </div>

          <label>
            Vorname
            <input
              value={form.firstName}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  firstName: event.target.value,
                }))
              }
              placeholder="Vorname"
            />
          </label>

          <label>
            Nachname
            <input
              value={form.lastName}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  lastName: event.target.value,
                }))
              }
              placeholder="Nachname"
            />
          </label>

          <label>
            Personalnummer
            <input
              value={form.personnelNumber}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  personnelNumber: event.target.value,
                }))
              }
              placeholder="Optional"
            />
          </label>

          <div className="form-grid">
            <label>
              Wochenstunden
              <input
                type="number"
                min="0"
                max="60"
                step="0.5"
                value={form.weeklyHours}
                onChange={(event) =>
                  setForm((current) => ({
                    ...current,
                    weeklyHours: Number(event.target.value),
                  }))
                }
              />
            </label>

            <label>
              Vertragsart
              <select
                value={form.contractType}
                onChange={(event) =>
                  setForm((current) => ({
                    ...current,
                    contractType: event.target.value as ContractType,
                  }))
                }
              >
                {contractTypes.map((type) => (
                  <option key={type} value={type}>
                    {type}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <label>
            Dienstprofil
            <select
              value={form.shiftProfile}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  shiftProfile: event.target.value as ShiftProfile,
                }))
              }
            >
              {profiles.map((profile) => (
                <option key={profile} value={profile}>
                  {profile}
                </option>
              ))}
            </select>
          </label>

          {form.shiftProfile === "Individuell" && (
            <div className="individual-shifts">
              <div className="field-title">Erlaubte Dienste</div>

              <label className="check-row">
                <span>Frühdienst</span>
                <input
                  type="checkbox"
                  checked={form.individualShifts.early}
                  onChange={(event) =>
                    setForm((current) => ({
                      ...current,
                      individualShifts: {
                        ...current.individualShifts,
                        early: event.target.checked,
                      },
                    }))
                  }
                />
              </label>

              <label className="check-row">
                <span>Spätdienst</span>
                <input
                  type="checkbox"
                  checked={form.individualShifts.late}
                  onChange={(event) =>
                    setForm((current) => ({
                      ...current,
                      individualShifts: {
                        ...current.individualShifts,
                        late: event.target.checked,
                      },
                    }))
                  }
                />
              </label>

              <label className="check-row">
                <span>Nachtdienst</span>
                <input
                  type="checkbox"
                  checked={form.individualShifts.night}
                  onChange={(event) =>
                    setForm((current) => ({
                      ...current,
                      individualShifts: {
                        ...current.individualShifts,
                        night: event.target.checked,
                      },
                    }))
                  }
                />
              </label>
            </div>
          )}

          <label>
            Bemerkung
            <textarea
              value={form.note}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  note: event.target.value,
                }))
              }
              placeholder="Optionale Bemerkung ..."
              rows={4}
            />
          </label>

          <label className="toggle-row">
            <span>
              <strong>Mitarbeiter aktiv</strong>
              <small>Inaktive Mitarbeiter werden nicht eingeplant.</small>
            </span>

            <input
              type="checkbox"
              checked={form.active}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  active: event.target.checked,
                }))
              }
            />
          </label>

          <div className="form-actions">
            <button className="secondary-button" onClick={openNew}>
              Zurücksetzen
            </button>

            <button
              className="primary-button"
              onClick={save}
              disabled={!form.firstName.trim() || !form.lastName.trim()}
            >
              {editing ? "Speichern" : "Mitarbeiter anlegen"}
            </button>
          </div>
        </aside>
      </div>
    </main>
  );
}

export default EmployeeManagement;
