export const title = "Concurrent Stock Addition";

export function state({ stock, outcome }) {
  const results = Object.values(outcome).sort().join(", ");
  return `Stock ${stock.toLocaleString("en-US")} (${results})`;
}

export function step(action, from, to) {
  if (action === "Done") return "Both requests finished";

  const previous = Object.values(from.outcome);
  const result = Object.values(to.outcome).find((value, i) => value !== previous[i]);
  return {
    Added: "Add one unit (204)",
    Conflict: "Reject at the stock limit (409)",
    DatabaseOverflow: "PostgreSQL rejects integer overflow",
  }[result];
}
