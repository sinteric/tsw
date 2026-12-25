export interface SignUpForm {
  name: string;
  email: string;
  age: string;
  website?: string;
}

export type Errors = Partial<Record<keyof SignUpForm, string>>;

export interface CheckResult {
  errors: Errors;
  canSend: boolean;
}

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const WEBSITE = /^https?:\/\/[^\s/.]+(\.[^\s/.]+)+(\/\S*)?$/i;
const MIN_AGE = 13;
const MAX_AGE = 120;

export function checkForm({ name, email, age, website }: SignUpForm): CheckResult {
  const errors: Errors = {};

  if (!name.trim()) errors.name = "Enter your name.";

  if (!email.trim()) errors.email = "Enter your email address.";
  else if (!EMAIL.test(email.trim())) errors.email = "Enter a valid email address.";

  const years = Number(age);
  if (!age.trim()) errors.age = "Enter your age.";
  else if (!Number.isInteger(years)) errors.age = "Age must be a whole number.";
  else if (years < MIN_AGE || years > MAX_AGE) {
    errors.age = `Age must be between ${MIN_AGE} and ${MAX_AGE}.`;
  }

  if (website?.trim() && !WEBSITE.test(website.trim())) {
    errors.website = "Enter a web address starting with http:// or https://.";
  }

  return { errors, canSend: Object.keys(errors).length === 0 };
}
