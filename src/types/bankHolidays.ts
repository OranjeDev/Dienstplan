export type BankHolidaySettings = {
  christmasEve: boolean
  newYearsEve: boolean
  /** Betriebliche Sondertage, die zusätzlich in diese Kategorie fallen. */
  specialDayIds: string[]
}
