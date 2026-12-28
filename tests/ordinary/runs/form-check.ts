export function checked(n: i64): string {
  const ages = ["", " ", "12", "13", "44", "44.5", "x4", "121", "-3"];
  const sites = ["", "  ", "https://a.example", "a.example", "http://b.example/x y"];
  const out: string[] = [];
  for (const age of ages) {
    const website = sites[(n + age.length) % sites.length] ?? "";
    const form: SignUpForm = { name: n % 3 === 0 ? " " : "Ada", email: n % 2 === 0 ? "ada@a.example" : "ada", age };
    const { errors, canSend } = checkForm(n > 5 ? form : { ...form, website });
    out.push(`${canSend} ${Object.entries(errors).map(([k, v]) => `${k}=${v}`).join()}`);
  }
  return out.join("; ");
}
