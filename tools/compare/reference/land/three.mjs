// A resolve hook for Node (`node:module`'s `register`): the bare `three` that some of the reference's files import, as
// the page's import map gives it, sent to the vendored copy named in THREE_URL.
export async function resolve(specifier, context, next) {
  return next(specifier === 'three' ? process.env.THREE_URL : specifier, context);
}
