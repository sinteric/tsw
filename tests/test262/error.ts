export function Error_prototype_stack_getter_receiver_is_proxy_3() {
  let stackTrapCalls = 0;
  return stackTrapCalls;
}

export function Error_prototype_stack_setter_receiver_is_proxy_14() {
  const target2 = { stack: 'old' };
  return target2.stack;
}

export function Error_prototype_toString_15_11_4_4_8_2_1() {
  const errObj = new Error();
  errObj.name = "";
  return errObj.name;
}

export function Error_the_initial_value_of_errorprototypemessage_is_the_empty_string_1() {
  return new Error('a').message;
}

export function Error_the_initial_value_of_errorprototypemessage_is_the_empty_string_5() {
  return new Error().message;
}
