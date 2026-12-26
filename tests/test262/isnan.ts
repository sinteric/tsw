export function isNaN_return_false_not_nan_numbers_1() {
  return Number.isNaN(0);
}

export function isNaN_return_false_not_nan_numbers_2() {
  return Number.isNaN(-0);
}

export function isNaN_return_false_not_nan_numbers_3() {
  return Number.isNaN(Math.pow(2, 53));
}

export function isNaN_return_false_not_nan_numbers_4() {
  return Number.isNaN(-Math.pow(2, 53));
}

export function isNaN_return_false_not_nan_numbers_5() {
  return Number.isNaN(1);
}

export function isNaN_return_false_not_nan_numbers_6() {
  return Number.isNaN(-1);
}

export function isNaN_return_false_not_nan_numbers_7() {
  return Number.isNaN(0.000001);
}

export function isNaN_return_false_not_nan_numbers_8() {
  return Number.isNaN(-0.000001);
}

export function isNaN_return_false_not_nan_numbers_9() {
  return Number.isNaN(1e42);
}

export function isNaN_return_false_not_nan_numbers_10() {
  return Number.isNaN(-1e42);
}

export function isNaN_return_false_not_nan_numbers_11() {
  return Number.isNaN(Infinity);
}

export function isNaN_return_false_not_nan_numbers_12() {
  return Number.isNaN(-Infinity);
}
