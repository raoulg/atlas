# Atlas — the mathematics

Atlas draws a small piece of mathematics. This page names every notion it uses, once: what the
notion is, what it is in Atlas, and where it lives. The design (`design.md`) is the engineering
of these notions, the principles (`principles.md`) are the laws `atlas-code check` asks of code. A
notion Atlas starts to use is added here first.

Each entry says **what** the notion is, what it is **in Atlas**, and **where** it lives: a section
of the docs, a file of the engine, or a principle by its id.

## Category theory

### A category of places and functions
**What.** A category: objects, arrows between them, and composition of arrows.
**In Atlas.** The objects are places where data rests: Memory(type), File(path), Database(table),
Network(url), Process(command), Screen(human), Library(what a dependency produces),
Global(a value a module keeps). The arrows are functions. Composition is call order, and a route
is a composite from an entry point to the places it reaches.
**Where.** `design.md` §0; `flow.rs`.

### Effects belong to the arrow
**What.** In a type-and-effect system, what a function does to the world is part of its type.
**In Atlas.** A function's domain is its parameters plus what its body consumes; its codomain is
what it returns plus what it writes, sends or runs. A file written is as much a part of the
arrow as a value returned.
**Where.** `design.md` §0; `effects.rs`, a node's touches. Held by `engine/tests/arrows.rs`: a touch changed marks its
function as a type it gives does.

### A route's domain and codomain
**What.** An arrow `f: A → B` has a domain and a codomain; in a composite `g ∘ f: A → C` the
object `B` between them is neither. A place whose state an arrow uses and changes is in both:
`S → S′`.
**In Atlas.** A route's places are drawn by what the route does with their content. A place stands
left, in the domain, when the route uses what was there for what it makes. It stands right, in the
codomain, when the route leaves something in it. What the route reads back of what it wrote, or
reads only to check or count, it does not use: that place stays in the codomain. Whether a read is
used is a fact of the step's body: what the call gives reaches the step's codomain (it is returned,
handed to a call, kept in a field) through the names it is bound to and the values a call on it
changes (`f.read_to_string(&mut s)` makes `s` from `f`, through `?` and `.unwrap()` alike), and what a
listener's function is handed is what its event brings (`conn.on("data", (chunk) => ..)` uses the read
where `chunk` goes on); or it only decides a choice, goes to an error or is dropped, and is a check. A
value handed to a call reaches the codomain whatever becomes of what the call gives back, so a binding whose
names nothing reads (`_ = f(x)`, `done = f(x)`, `let _ = f(x)`, `void f(x)`) is dropped as `f(x);` is, and a name
that is read only in a condition is a check. A `match` takes its subject apart into the names its arms bind and its
own value, as a binding does: arms that bind nothing only decide. A place one step
writes and a later step reads and uses is the object between them, and stands between them. A
place the route reads and then writes on is in both: two projections of one place, `from X` on
the left and `into X` on the right. A place it writes only before it reads there, and only in an
arm (a file downloaded where it is missing, a cache filled on first use), it makes sure of: what
it reads there is its input, and the place stands between the step that fills it and the step
that reads it. A read is preceded by a write only when the write happens whenever the read does,
not in one branch of a choice the read is outside. Two arms of one choice never run one after the
other: a place one arm writes and another reads finds what was there and is changed, in both. A
loop runs its body again: a read in a loop finds what a later round writes over, whichever stands
first in the loop. A call that may run one of several bodies (the overrides of a call by name, the
next method of a `super()` call) does at a place what one of them does, as the arms of a choice do; a
call that builds a class does there what the initializer it runs does, at the call's place in the order.
What a step a body calls finds there is what the body left, where the body wrote it before the call:
the step changes nothing the body found. The
route of a class is its doors, each called by the entry with no order between them: a place one door
finds and changes, the route finds and changes. Making a place's shape (a directory, a table's
schema) or testing it (whether a file is there, whether a value holds a key) puts and takes no
content: a test whose answer only decides a choice is that choice's condition, as any condition is,
and the place has no box and no line of its own unless the route reads or writes there. A connection that opens a database on a file names that file, so a directory made for the
file is made for the database. A request goes the way its method says, as a statement goes by its
verb: a `GET` takes what the place holds, a `POST`, `PUT`, `PATCH` or `DELETE` leaves something
there, and what such a request answers is what the place gives back of what it left, read back.
Where the code does not say which way a call goes (a file's mode or a request's method that is a
value), the place is in neither.

What a route gives back is in its codomain whatever its type. A value of no type of the code's rests in Memory of the
type its signature gives (`f64`, `Option<String>`, `list[bytes]`, out of the `Result` or `Promise` around it), and that
type is its *what*. Inside a route such a value goes back to the step that called it, or is a wire from its maker to its
taker: a vertex between two arrows, contracted, which keeps both ends. At the route's border the taker is the caller
beyond the plan, so the vertex is an end, between no two arrows of the picture: contracting it would drop the end, so it
stays a place, the box of its type on the right, as a type of the code's does. So does what a door of a class route gives
back, since the caller of each door is beyond the plan too. A constructor is a door like an initializer: a class with no
methods is built from its fields (`Order(id=..)`, `Order { id }`, a literal of its shape), and its route ends at the class
it builds; an initializer that is a route of its own builds its class.
**Where.** A function's `reads_back` and `updates` (`flow.rs`); a read's `checks` (`Steps::mark`,
`body.rs`, with each language's `UseSyntax`); a request's way, `knowledge::REQUEST_WAYS`, and
`Touch::side` (`flow.rs`); `sideOfRoles` in `viewer/plan.js`. What a route gives its caller beyond the plan,
`resultPlace` and `givesBeyond` in `viewer/plan.js`; a class's constructor as a door, `body_of` (`flow.rs`). Held by
`plans.rs` (`every_route_ends_at_a_place`) and the pair `ends` (`common::a_route_ends_at_what_it_gives_back`, held in
`pairs_python`, `pairs_rust` and `pairs_typescript`).

### The effect functor
**What.** A functor maps objects to objects and arrows to arrows, keeping composition.
**In Atlas.** `F: Graph → W` sends each function to the arrow from what it takes in to what it
hands on, in the small category W of resting places. The overview of a codebase is the image of
F; refining W refines the picture.
**Where.** `design.md` §1, "The plaat is a functor image"; `flow.rs`. Held by `engine/tests/arrows.rs`: what a function
does at places, composed from its calls (`flow::arrows`), is what the body with every call written out in its place does.

### Generators and composites
**What.** A graph of arrows (a quiver) generates a free category, whose arrows are its paths.
**In Atlas.** A step's own arrow is a generator; what it reaches is a composite. The two are
different quantities and are never merged (the sixth sentence). Whatever compares two pictures,
compares generators.
**Where.** `CLAUDE.md`, sentence 6; `design.md` §0.

### Currying: a class is the arrow it carries
**What.** In a category with exponentials, an arrow of two arguments is an arrow of one that gives an arrow:
`Self × A → B ≅ Self → (A → B)`. The two say the same, and the second names what the first leaves implicit: the arrow
`A → B` that is left once the first argument is fixed.
**In Atlas.** A class with a constructor and a method says the right-hand side: the constructor fixes `Self` from the
configuration, and the method is the arrow `A → B` that the instance then is. So a class is a block of the code's
hierarchy below its module, holding its constructor and its methods; closed, it is one arrow, from what its methods take
to what they give, and the instance between constructor and method is internal to it and on no border. A class of one
function is that function, as a package with one child is passed through. Opening the block is zooming in: the
constructor, the methods and the instance between them. The classes of a package that keep the promise of one base
(Behavioural subtyping) are one block above their own, named by the base and counting them (`BaseAggregator · 5`): the
quotient by base class (sentence 4), taken on the functions as a family takes it on the types. A base of one class is
that class, a base whose only child is a base is that one, and a base that holds every function of its package is the
package. The quotient sends a class to the base it names, so two more classes of it are blocks where they hold two boxes
or more: under a base that has bases below it, the classes that name the base itself (`only BaseComponent · 5`), beside
the blocks of the bases below; and beside the blocks of a package's bases, the code that names no base at all, its
functions and its other classes (`no base class · 9`). Where no base has a block, nothing is set apart from one. A
package of modules can be opened by base class instead of by module (`V.open.flat`): its functions stand in
it directly, in their classes and bases, whatever file they are written in; both are quotients of the same functions,
and the reader picks which. Where a library says which method a call of an instance runs (torch's `Module` runs
`forward`), the arrow `A → B` the class carries is that method, and the class is a route of its own (`EntryKind::Class`,
`Class · Head`): the route starts at the method, its stages are its steps, and the constructor, which fixes `Self`, is
no step of it. Which method that is, is the library's fact (a table); everything drawn inside the route is the generic
route. The route is the class's own, the same whether or not a script runs it. A folder opens on the outer one of the
classes its scripts run: the one no other of them runs or builds in its own code (a module that runs its submodules),
none where two stand outermost; a folder whose scripts run none opens on its outline (An outline as a picture).
`atlas-code view`, the MCP's `view` and the file tree of `serve` ask one function where a folder starts
(`page::Places`). Two such classes of one name are
told apart by the fewest last parts of their modules that differ (`01_kernels.Kernels`, `02_state_and_gates.Kernels`).
**Where.** `classBlocks`, `blockHolds` and `overviewOpen` in `viewer/plan.js`; `mark_called_classes` in
`engine/src/python/passes.rs` (from `knowledge::PYTHON_CALL_RUNS`), `story::folder_route` and `page::folder_route`
(`cli`), told apart on the pair `pairs/designs` (`pairs_python.rs`,
`a_module_is_a_route_its_forward_pass_whatever_runs_it`, `a_folder_opens_on_the_outer_module`, `modules_of_one_name_are_told_apart_by_their_module`); `Opened::classes`, `bases` and `flat` in
`engine/src/sight.rs`; held for every set of open blocks by `overviewFaults` and `focusFaults` in
`engine/tests/plans.mjs`, and told apart on the pair `pairs/blocks` (`plans.rs`,
`the_classes_of_one_base_are_one_block_and_a_class_is_the_block_of_its_functions`).

### A container is composition written as data
**What.** Arrows `f₁: A → B`, `f₂: B → C`, … compose to one arrow `fₙ ∘ … ∘ f₁`. The composite can be written as a term
(`f₃(f₂(f₁(x)))`) or kept as data, the list `[f₁, f₂, f₃]` with one rule that composes it when it is applied. Both say the
same arrow: they are forms of one construct (Pushout: forms that say the same thing).
**In Atlas.** A library class whose instance, called, runs the values it was built of in order (torch's `Sequential`,
vectormesh's `Serial`; a table, `knowledge::PYTHON_RUNS_IN_ORDER`) is that list. A field a constructor binds to one
(`self.block = nn.Sequential(a, b, c)`) is a composition: a body of its own (`NodeKind::Composition`), no method of its
class and no route, whose steps are the members in the order the container runs them, each taking what the one before
gave. A call of the field (`self.block(x)`) is a step of the method that makes it, named by the container and the field as
the code writes it (`Sequential · self.block`), and opens into its members, each named by its class: a class of the
program's own opens further into what its call runs, a library's is a step of its name. The same layers bound one by one
and called written out (`self.c(self.b(self.a(x)))`) draw the same steps and the same lines; only the instance differs,
handed to the container once through its field and to each layer through its own. A member is a value the container's
constructor is handed for its members: one a step makes, each one `append`ed to a list handed whole, or each value a loop
goes through. The members a loop builds are one member under the loop's head, said on its step
(`Linear × for a, b in pairwise(widths)`, `Node::loop_heads`); the loop as a frame of its own is #485. The members a table
holds (`ACTIVATIONS[config.activation]()`) are a coproduct: the arms of the choice its key makes, each taking the value
before it and giving the same value after it (Coproducts).

A member appended under a condition alone (`if config.norm: layers.append(norm)`) is in the composite when the condition
holds and absent when it does not: the composite is `(norm + 1) ∘ g`, where `1` is the identity and the value passes it by.
So the member stands in the one arm its condition has, and both the member and what came before it may be what the stage
gives. Members under one condition, one after the other, are one place of the same kind, whatever the lengths of its arms:
an arm is the composite of its members (`[a, b]` runs `b ∘ a`), the place is the coproduct of its arms (`(b ∘ a) + c`, or
`(b ∘ a) + 1` where one arm runs none), and what follows takes the one value of the arm that ran. Where an arm runs no
member that value is what reached the place, under its own name, as `h = f(h)` under a condition rebinds `h`; `norm + 1`
is the case of lengths one and none (`Member::within`, `Member::optional`). A field *bound* in one arm alone (`if config.skip: self.projection = nn.Linear(..)`) is no such choice: in the
other arm the field holds no value and a call of it fails, so there is no arrow there for `+ 1` to stand beside. The
condition says where the field is defined, which is the binding's own fact; what a call of the field runs is the one
value it can hold. A field bound in two arms or more is a choice between its bindings, each a composition from what the
call is handed to what it gives; it names a container only where every binding builds the same one. A field bound once to a library's value that is no container is a step named by its
class (`self.classifier(h)` is `Linear`).
**Where.** `compositions` in `engine/src/builder.rs`; `Node::bound` and `bound_label` in `engine/src/model.rs`;
`mark_runs_on_call` in `engine/src/python/passes.rs`; `boundLabel` and `loopOf` in `viewer/plan.js`; held on the pair
`pairs/composed` (`pairs_python.rs`, `composed_a_container_is_a_body_of_its_members_in_order`,
`composed_a_container_runs_as_its_layers_written_out`, `composed_arms_of_any_length_compose_as_written_out`, `composed_a_layer_built_in_the_forward_pass_is_a_step_of_every_call`)
and its `clean.plan`.

### The terminal object
**What.** A terminal object 1 has exactly one arrow into it from every object.
**In Atlas.** A function that gives nothing back and has no effect is that unique arrow `A → 1`:
it tells its caller nothing. Either it is dead, or it changes something the code does not show.
The graph cannot tell that arrow from one whose effect Atlas does not model: where a body runs a
call no table describes (a library's call, a callback in a field, a method nothing implements),
the finding names that call as what Atlas cannot see, and asks whether it is dead only where it
sees everything the function runs. A route is such an arrow where its code, as the graph holds it, gives nothing back,
changes nothing, writes, sends or runs nothing and raises nothing: it ends at 1, which is no place, and that is a finding
of the program, never a fault of the picture. A sketch's body that only says it is unbuilt (`...`, `todo!()`) raises no
error of the code's.

An arrow out of it, `1 → A`, is a value of A. So a constant is a function without parameters: `LIMIT` and `limit()` say one
thing, and who reads the one uses it as who calls the other does (Uses).
**Where.** Principle `nothing`; `Node::unseen`, `Node::declared` (`body.rs`, `Steps::dropped`); for a route, `codeGives`
in `engine/tests/plans.mjs`, read from the graph and never from a plan.

### Coproducts
**What.** A coproduct A + B: a value is one of the alternatives, and a function out of it is a
case for each.
**In Atlas.** A sum type (`Result`, an enum, a union) is taken apart where it arises, and a
choice between alternatives is made once, in a place with a name. A union written in place in a
signature is the coproduct a named one is, one object however and wherever it is written. Where the
program gives its types one name (`Found = Frame | Missing`), it is the object of that name. Where
the program gives them no name, or two, the code does not say which it is, so it is an object of its
own beside those, and has no name; the name a library gives them is the library's. A module defines
what it names, so no module defines such a union: it is its variants. It depends on nothing but
them. Code uses what it writes, the name or the types, and only the reader sees which, so the line
from a function to the type says it (`Edge::spelled`): `find() -> Frame | Missing` uses `Frame` and
`Missing`, as `f(a: Frame, b: Missing)` does, also where the two are imported under other names, and
nothing of a module that writes the same union elsewhere, or gives it a name `find` does not write.
A quotient sends a sum to what it sends the variants to, so a written sum stands in a block (a
module, a package, a part, a library) exactly when all its variants stand there, and a union over
two blocks stands in neither. Each quotient is asked of the variants, never of the block a finer one
gives the sum: a union over two modules of one package stands in no module, and in that package. A
library is no block of the repository, so a union with one of its types among the variants stands in
no package and no part. Two parts that write a union of types past the code write one object, as
they do where they name one such type. A graph that holds a written sum holds its variants: what it
keeps of a library is what the project reaches, and a signature that writes a union reaches its
variants as one that writes them apart does. What draws or reads a block asks none of a sum that
stands in none: a function has a part for its language and an entry for its place among the ways in,
and a sum has no code and no entry; the overview puts a type where it is made and taken ("The types
of one home"), which says nothing of where it is defined. So the box of a written sum says the
smallest package or module that holds it, and nothing where none does, and takes the hue of the
overview's package it stands in, and no package's hue where it stands in none. It goes by its
variants' names, each as Atlas says a type (`billing.Frame | orders.Frame` where two go by one
name), in the order the code declares them: by their modules' names, in a module by their lines, and
what lies past the code last. Which module is read first is no part of any of this. The copairing
has to stand somewhere:
one function that takes the sum apart is where it stands, and
`sums` asks only when two or more take it. `1 + T`, a value that may be absent (`T | None`,
`Option<T>`), is not asked by `sums`: its consumers ask whether it is there, not which outcome it
is. By naturality, `h ∘ [f, g] = [h ∘ f, h ∘ g]`: arms that each make their value by the same step
are that step with a choice of what it is handed, no choice of where the value comes from, and
`choices` asks only of arms whose steps differ. A choice in a body is a
coproduct of its arms, each injected by what decides it as the code writes it (`when not
raw.exists()`, a `match` pattern, `otherwise`). A choice of one arm is a coproduct with the
identity, `f + 1`: its steps run when the condition holds and nothing runs otherwise, so it is
drawn as a choice too. A library may give the injection of such a choice a name (vectormesh's `@option("skip")` on the
method the arm runs): nothing new is drawn, the choice is read from the code as before, and its title names it
(`option skip · if self.config.skip`) where it would read `only when self.config.skip`. An arm is the composite of what it runs, so a choice inside an arm beside other steps of it
is a coproduct inside that arm (`if keep: open_shelf(); if report: keep_report()` is `(open_shelf ; (keep_report + 1)) + 1`),
a frame in the arm's branch, never another branch beside it: one run takes one branch of each frame it enters, and a run
through both is one run. Coproducts are associative, `A + (B + C) = A + B + C`: an arm that runs nothing but one choice
inside it is that choice, whose arms are branches of the one around it, each decided by the arms on its path (an `else`
whose only statement is an `if` is an `elif`, as a chain of guards with nothing between them is) (#357). In `x ?? y`, `x || y` and `x && y` (Python's `or` and `and`, Rust's
`x.unwrap_or_else(..)`) the left always runs and its value goes on where it holds, so it is no arm; the right is
the one arm. What goes on past them is the left's value where the arm does not run and the arm's where it does, as
in `match x { Some(v) => v, None => y }`: a body that gives back `x ?? y` gives back both. A guard, a choice none of whose arms runs on past its end and that has no arm for when none
is chosen (`if not xs: return Failed(..)`), is that choice with what follows it in its block as its last arm: `return
Fit(..)` after it runs otherwise, as an `else` would write it. A repository's graph is the coproduct of its parts' graphs, glued only
along the libraries and places of the world they share (a pushout over those): two parts whose code
holds one name stay two, each name injected under where its part lies (`orders/app`, `billing/app`).
Two parts share a library when they read the same code, and the directory a library is read from names its code
(Cargo's registry keeps one directory per version, an environment its own copy): a library the parts read from one
directory is one library under its own name. Each part keeps of it the fiber over what that part reaches, so two
parts that reach it differently read its nodes differently: one keeps `save` as the border of its fiber, with what
`save`'s callees touch glued into it, the other reads the callees. The node both keep is the common refinement of the
two readings, which is the fiber over the union of what they reach: every part that shares the directory reads it over
what all of them reach, so each part's node is that one reading and the merge holds it, in whichever order the parts
come (#377). Where a library's code lies is the language's to say, from the file that imports it
(`Language::library_code`): Cargo's per crate, from the crate's manifest and the workspace's one lock, so two members
on two versions name two directories (#378); TypeScript's through `node_modules`; Python's through the environment's
search places. A library read from several
directories is one library per directory, since a version's types and bodies are its own (rustc tells `Value` of
1.0.151 from 1.0.154's): each takes its name with its version after it (`serde_json-1_0_151`), or, where the
versions do not tell the directories apart, the place where its first reader lies, and the names past its fiber take
that name too. A name past the code that two parts both name holds no code to differ in, and is one node.
Each part is read in one language, so the graph's languages are the image of its parts': a set, empty for no parts,
the union of theirs for a merge (`model::Languages`); one language is a value of the closed set Atlas reads (`Lang`).
A call into a family runs one of its overrides, decided at run time, so its codomain is the coproduct of theirs: it
hands on each error any of them can end with, as a call hands on each its one callee can end with, never one chosen
for it (#213). A method a family only declares (an abstract method, a protocol's or an interface's method, a trait's
method without a default body) runs no body, so it has no arrow of its own: it takes, gives and touches nothing, in
every view. Its signature is the type of the arrows its members are, a hom-set they inhabit, never an arrow; it stands
where the family's quotient draws it, on the border of the family opened by base class. A call of it is the coproduct
of its members alone, and where the code does not say which member runs, it may run each (#430).
**Where.** Principles `sums` and `choices`; `Node::whens` (`body.rs`), `arms_of` and `guarded_by` (`tree.rs`), `Item::Choice` (`flow.rs`),
the MCP tool `choices`; `parts::apart`, `parts::versions`, `parts::beyond`, `parts::merge`, `Language::library_code`, `Graph::rename`, `Graph::libraries` and
`model::Dependency`, held by `engine/tests/versions.rs`, `two_versions_of_a_library_are_two_libraries` and
`a_library_two_parts_read_is_read_over_both_their_reach` (`pairs.rs`) and `a_merge_holds_each_id_once` (`merge.rs`); `Site::fails` and `settle_fails` (`builder.rs`);
a sum written in place: `model::sum` (`of` its id, `stands` where it stands), `GraphBuilder::written_sum`, `Edge::spelled`, `Graph::uses`,
`Graph::rename`, `parts::assign`, `inUnit` and `standsIn` (`viewer/plan.js`), held by
`a_program_read_in_another_order_is_the_same_graph`, `a_cycle_is_one_of_what_the_modules_name` and
`a_union_written_in_place_is_the_one_the_program_names_once_or_its_variants` (`reading_order.rs`), the pair `sums/desk`,
`two_parts_are_named_apart` (`pairs.rs`), `a_sum_only_the_library_writes_is_the_librarys` and `a_librarys_sum_is_held_with_its_variants`
(`libraries.rs`), `a_merged_sum_is_a_librarys_where_every_part_says_so` (`merge.rs`),
`the_union_of_two_readings_uses_what_either_uses` (`diff.rs`), `the_id_of_a_sum_says_its_variants`,
`a_sum_written_in_place_stands_where_all_its_variants_do` and `a_module_says_what_the_graph_says_of_it` (`plans.rs`);
a declared method: `Node::declared`, set by each reader, held by the pair `abstract` (`pairs.rs`, `a_declared_method_*`).

### Lenses
**What.** A lens on S has `get: S → A` and `put: A × S → S`, and a lawful one gets back what
it puts: `get(put(a, s)) = a`.
Lenses compose: a lens `S ⇄ B` followed by the projection of `B` onto one of its fields `B ⇄ A`
is a lens `S ⇄ A`. Through a variant of a sum the projection is partial (a prism), and the
composite gives `A` back when the value is that variant; a sum given a name is the same sum, so
the prism goes through the name. A family of lenses `S ⇄ A_k` indexed by
a key `k` (a row by its id, a tile by a point it holds) takes the key to choose the lens, not as
the value it puts.
**In Atlas.** A class that writes a place and gives back a value from it is a lens on that
place, the place being what the code names: a table, a file by its path or by the value that holds
it, never a database as a whole or a file known only by its format. Atlas asks the law at the
level of types, a necessary condition of PutGet where the focus is right: what goes in as a
`Graph` comes back as a `Graph`, as it is or inside what a get gives (`has` and `variant` edges,
and a subclass, a variant of a sum left open). A constructor that reads the place is a get of its
class. What a put takes is what reaches the place through its body's steps, by what each is
handed and gives; a parameter handed only to reads, or only to a statement's key (`WHERE`), is a
key. A view is the `get` of a lens with no `put`: it only reads.
An id is a value of the coproduct `Code ⊔ Beyond`: what the reading holds as code (the program, and a library read as
code: `plotkit.data.load`), or a name past the fiber the graph keeps of a library, an `External` node with no body
(`ext:plotkit.data.load` at `--libraries 0`). The tag of the second injection is a prism: `of` makes a name past the
code an id, `path` takes it back, `path(of(p)) = Some(p)`, `of(p) = id` wherever `path(id) = Some(p)`, and an id of
the code's has no path. What a reader resolves a name to is a value of the coproduct (`Resolved`); the graph keeps its
id, the key its edges, its indexes and the page share. Either injection says a dotted name a reader finds the node by
(`model::dotted`). A sum written in place says none: it is one object however and wherever it is written ("Coproducts"),
so no module or place that writes it is part of its id, which is the set of its variants' ids (`model::sum`); a list
names it as Atlas says it everywhere, by its own name (`model::said`).
**Where.** Principle `lens`; `design.md` §1; `model::ext`, `model::sum`, `model::dotted` and `model::Resolved`, held by
`engine/tests/readers.rs` (the tag is spelled once) and `engine/tests/one_name.rs`.

### Pullback: a filter
**What.** The pullback of `true` along a predicate `p: G → Bool` is the part of G where p holds.
**In Atlas.** A filter (a route, an entry point, an edge kind, one part) keeps that part: its
nodes and the edges between them.
**Where.** `design.md` §1, "Fibers".

### Errors counted on the arrow
**What.** A function that may fail has the codomain `B + E`: what it gives, or an error. In a composite
`g ∘ f` the object between the two is what `g` takes; a summand nothing takes is carried to the end of the
composite unchanged, by the copairing `[g, id_E]`.
**In Atlas.** An error a later step takes (a handler that uses what it caught) is an object between two
arrows and is drawn as one. An error that only leaves, handed on from border to border up to the route's,
is the summand `E` of every step that hands it on. Drawing each such error as a box is one level of zoom;
counting it on the arrow is the coarser one, and it is the one a route opens at: a step that hands errors on
carries their number (`+2 error types`), as the frame of an opened step does, and the view says how many the picture
counts. `errors` in the view draws them as boxes. The counted picture is the drawn one less those errors:
the same steps and frames, every other box, every other line. The overview and a focus count by the same
rule on their own boxes, the types: a type that every function that makes it hands on as an error is an error
of the program, and where no function takes it, it is counted on the packages and classes that hand it on.
**Where.** `plan.js`: `foldErrors`, the last arrow of `plan`, and `overviewBase`, which marks such a type; the view's `errors` (`sight.rs`). Held by
`engine/tests/plans.mjs`, `errorFaults`, which draws every view state both ways and compares them.

### The receiver is a channel of its own
**What.** A method is an arrow `m : S × A → B`, and a value `s : S` gives the arrow `m(s, −) : A → B`, its
partial application. A class whose constructor takes settings is the family of those arrows: `Scale(2.0)`
picks one, and `scale.apply(readings)` applies it. The instance is which arrow runs; the data is what it
runs on. A constructor with the methods run on what it made is one object of the zoom by class, a block
(sentence 4), where those steps are convex in the route. Where another step stands between them the block
is no quotient, and the name of the value carries the same fact.
**In Atlas.** A call hands a value for what it runs on (`Slot::Receiver`) or for a parameter, and the two are
different channels. A line of a route that stands only for a step running on a value a constructor made
there, and the code names, is said on the step (`scale.apply`; on the frame of an opened step) and not
drawn. Every line a closed step's body draws from the value it runs on is that one line: inside a method
the receiver is the one way to it, through its fields and its parts (`self.conv(x)` runs on a part,
`model.conv.forward`). Opened, the same lines are said on its frame, whichever box inside draws them: which lines are
the running is a fact of each fine line, so naming commutes with opening (rule 1 of "Refinement keeps what it does not
refine"). A step that is handed the same value for a parameter too takes it as an input and
keeps the line, as a function handed the instance does, or a caller that takes a field out of it; opened, the call
inside it that runs on the value keeps it too, since the value came in as data. A value
no constructor made in the route (a tensor, a path) is the data its method works on and keeps its line.
What a step reads of its receiver is a lens into what the constructor was handed: the constructor set each field from
fields of its configuration (`Set::reads`, fields and never the methods a value is called by, through the names it
bound before: `self.noise = Noise(sigma=config.sigma)`
reads `sigma`), and a step that reads the field reads those. A route that runs on an instance lists them once, under
it, each under the first step that reads it, a field that decides a named choice marked (`receiverReads`): the channel
drawn once instead of on every step.
`receivers` in the view draws the lines. The named picture is the drawn one less those lines: the same
steps, frames and boxes.
**Where.** `plan.js`: `foldReceivers`, after `foldErrors` in `plan`; `onlyRuns`, `ranOn`, `entered` and `built` say
which lines; the view's `receivers` (`sight.rs`). Held by `engine/tests/plans.mjs`, `receiverFaults`, which
draws every view state both ways and compares them and opens each closed step of the named picture (`namedOpenings`), by the
program `engine/tests/plans/runs-on-its-fields`, and by the pair `engine/tests/pairs/applied`
(`pairs_python.rs`). The configuration a route reads: `Set::reads` (`body.rs`, `fields_read`), `receiverReads` in
`plan.js`, drawn under the route's frame by `viewer/index.html`; held by the pair `pairs/designs`, the engine's half by
`pairs_python.rs` (`a_field_the_constructor_sets_reads_the_configuration_it_was_built_from`) and the row the page draws
by `plans.rs` (`a_design_draws_its_configuration_its_options_and_its_shapes`, through `plans.mjs --drawn`).

### String diagram: a value on its line
**What.** In a string diagram of a monoidal category the objects are wires and the arrows are boxes: `g ∘ f` is the box
`f`, then a wire labelled `B`, then the box `g`. The wire is the object; there is no box for it. Copying a value to two
arrows is a fork of its wire (the diagonal `Δ : B → B × B`). The diagram drawn with a box for every object (a
place-and-transition net) says the same thing at a coarser economy of ink.
**In Atlas.** Full draws every place as a box. Compact draws a route as its string diagram where the place is no more than
an object between arrows. A box of full stands on its line in compact if and only if it is a value in memory (a type's value
or a named one; no literal, no value read back into a choice, no library closed into one box) that exactly one step makes
and at least one other step takes, its maker not among them; a step whose frame says it runs on the value (the next entry)
takes it from the frame and is no taker. Such a value is the label of the lines from its maker to each taker, its name first
and then what is left of its type (`h · 2D`), and a value three steps take forks to three. Every other box stays a box: a
place of the world (data rests there past the route), the route's two ends (a value no step makes, one no step takes), a
value two steps make (a join, which a wire has no way to draw), a value its maker takes again, and a library closed into one
box (a box of the zoom, sentence 4). A family opened into its kinds refines the label of a value on its line and leaves it
there; a value comes onto a line only where the closed family's box was a quotient no wire draws (several values of the
family joined, so several makers), and its parts, each made once, are wires. The label of a line is the value: pointing at it selects the value as pointing at its box does.
Compact is a function of the full picture at the same view state with its errors counted and its receivers named, and it
drops no line of it: each entry of each map of a step's lines is as full holds it, stands under a value's label, or is said
by its frame, and each line on which a value stands holds what the maker's and the taker's maps held of it.
What is held by a test and what by argument: every route of every program under `engine/tests/pairs` and `engine/tests/plans`
is drawn compact at every set of open steps (all of them up to six steps) and compared with full there; at its closed
picture, and at every view state of the views law, compact is also opened as the page opens it. A family opened leaves every
value on the line it stood on, and puts a value on a line only where that line's two steps made and took a box of the closed
picture that the opening refined; a step opened refines the compact picture: its connections (each step that makes a value to
each step that takes it, on a line or through a box), the steps inside the opened step sent to it, are those of the closed
picture, a step whose frame says it runs on a value taking it from the frame. That the compact picture of every set of open steps refines the one of every subset is argued, not tested beyond
these openings: compact keeps every line of full, and full is held to the oracle at every set.
**Where.** `plan.js`: `compactOf` and `carriable`, the last arrow of `plan` where the view's `compact` holds; `carried`, which
`viewer/index.html` draws as labels on the lines, laid out top to bottom. Held by `engine/tests/plans.mjs`: `compactFaults`
(the comparison with full, with the definition above written out as `carriable`) and `compactOpenings` (families and steps
opened).

### What every arrow of a frame shares is the frame's
**What.** A frame is a step opened: the composite of the arrows inside it. A fact that holds of every arrow of a
composite (each runs on the same `s : S`, each is defined under the same guard, each may fail with the same `E`, each
maps within one family of types) is a fact of the composite, and holds of it once: `m(s, −) ∘ n(s, −)` is `(m ∘ n)(s, −)`
when both partial applications fix the same `s`, the coproduct `+ E` of every arrow is the coproduct of the composite,
and a subcategory closed under composition holds the composite of its arrows.
**In Atlas.** Compact says on the frame what all its steps share, and no step says it again: the value they all run on
(`self: Pipeline`; its box and its lines are not drawn, and each step is named without its class), that every one is
guarded (and what by), the errors every one hands on, and the stem of the type of every value line inside it (`Float
Tensor`; each line keeps its rank). A fact holds of every step of the program in the frame or the frame does not say it:
where one step lacks it, the steps that have it say it each, as full does, and a step whose frame does not say its errors
counts them as full does. A step that changes what it runs on keeps that line (`T × A → T`, the receiver as a channel,
above). A frame that holds one step is that step: a choice of one branch draws the step dashed, and after its name what
decides the choice as the code writes it (`if self.config.skip`, `otherwise`), or, where a library decorator names the
choice, that name (`option skip`), the condition then in the step's hover title.
**Where.** `plan.js`: `compactOf` (`shares`, a step's `framed` and `choice`), drawn in the frame's title by
`viewer/index.html`. Held by `engine/tests/plans.mjs`, `compactFaults` (each fact a frame says, asked of each step in it
in the full picture), and by the pair `engine/tests/pairs/stages` (`plans.rs`, and the engine's half in `pairs_python.rs`):
the clean side defines every stage under one wrapper, and its frame says it once; the shortcut leaves one stage out, and its
frame does not.

### A filter: the program without its test code
**What.** The predicate *test code* on the functions of the graph: a function is test code when it
is a test (an entry of kind `test`), when a reader marks it as test code (`Node::test`), or when it
stands in a module that is. Each language says what it compiles or collects only to test: Rust's
`#[test]`, an item under `#[cfg(test)]` and a crate's `tests/`; pytest's `test_*.py`, `*_test.py`,
`conftest.py` and a project's `tests/`; a `*.test.ts`, a `*.spec.ts`, what lies below `__tests__`
and a `tests/` beside a package's code. The readers hold it; no project declares it. A test is
what the runner collects and reports one by one: pytest's `test*` function of a file it collects
(or such a method of a `Test*` class), Cargo's `#[test]` function, the callback a `*.test.ts`
hands `it` or `test`, labelled by its string. The file that holds them is a module of test code,
never a test itself: one entry per collected test in every language (pytest collecting `test_*` is
Cargo collecting `#[test]` is vitest collecting `it`). The test code is read where the runner's
layout puts it, beside the package as well as in it: a project's tests are in its graph.
**In Atlas.** The overview is drawn on the fiber where the code is no test code, unless the reader
keeps the test code (the sight's `tests`). The fiber is the full subgraph on the functions of the
program: their own arrows, the calls between two of them, the packages and parts that hold a module
of the program, and of the types and places what those functions make, take and touch. A touch
whose path its callers make whole is a line where one conjunction of its formula holds (Who makes a
path whole), read with the test code false: a function that reads the path a test hands it reads
nothing of the program's there. A package holds tests beside the code they test, so the predicate is
not saturated by the package quotient (Saturation): the fiber is taken first, on the code, and the
overview is the quotient of what is left. The default leaves the test code out because the overview
answers what the program does, and test code is not the program: Cargo builds it only to test the
crate, pytest collects it, and a test is a way in from outside the program (the principles' reading).
The test code stays in the graph: its tests are routes of their own, and one click keeps it.
**Where.** `testCode` and `overviewBase` (`kept`, `whole`) in `viewer/plan.js`; the principles'
`test` in `principles.rs`, the same predicate; `entries::mark_tests`, which marks test code and
makes each collected test an entry, called by each language's `parse` with its runner's
`knowledge::TestConventions` (`PYTEST`, `CARGO_TEST`, `JS_TESTS`); the readers supply their syntax
and layout: `rust/passes.rs` (`cfg_test`), `python.rs` (`tests_beside`: the tests beside the
package, by the module names pytest gives them from the project's root, `tests.test_cli`),
`typescript.rs` (the tests beside `src/`) and `typescript/passes.rs` (`collect_tests`: a registered
callback is a function named by its string). Held by `engine/tests/pairs.rs`
(`a_test_is_an_entry_of_kind_test_in_every_language`, on `engine/tests/pairs/tests`: the fiber, the
test code and the tests' labels agree across the languages, and a test kept inside the package
cuts its module, one kept beside it cuts none; issues #403, #404) and `engine/tests/plans.rs`
(`every_package_view_is_the_image_of_its_plan`: the fine plan without the test code is the fiber,
taken on the plan, of the one with it, and every picture is the image of that fiber, for every set
of open packages; `test_code_cuts_a_package_in_two`: the counterexample to taking the quotient
first, in each language), on `engine/tests/plans/overview-tests`; issue #400.

### Coequalizer: a quotient
**What.** A coequalizer identifies what an equivalence relates.
**In Atlas.** Zooming out identifies the nodes of a class (by base class, by package, by
composition) into one box.
**Where.** `design.md` §1, "Quotients".

### Pushout: forms that say the same thing
**What.** A pushout glues two objects along what they share.
**In Atlas.** Forms that say the same thing are one construct, in every language: typer's
parameter default, clap's `default_value` and parseArgs' `default:` are each an option the
caller can override. The pushout is drawn, as the entry's usage line; the language's form lies
beneath it. An environment variable with a fallback (`os.environ.get("X", "d")`,
`process.env.X ?? "d"`, `env::var("X").unwrap_or("d")`) is that construct too, and so is any value
nothing in the program hands, with a fallback: one input, one place, drawn as its default and
decided by no code, since a run reads or writes one file whatever the input says. A type written
through an alias (`Order as Parcel`, `use tree_sitter::Node as TsNode`) is the type it stands for: a
parameter holds it by that type's name, as the type it takes is named (#216). A type written through the module that
holds it (`nn.Module`, `torch.nn.Module`, `model::Order`, `model.Order` of `import * as model`) is that type, and the
module it is written through is how the name is reached, no type of its own (Types are objects; #445).
**Where.** `CLAUDE.md`, "Isomorphic is the same"; `Entry::options`; `paths::or_else`; `model::resolve_held`; each
reader's `type_names`, held by `a_type_written_through_its_module_is_that_type_in_every_language` (`engine/tests/pairs.rs`).

### Paths as terms, directories as fibers
**What.** A path is a term in a small algebra over a root: a root (a literal, a parameter, an
input with a default, where the package's code lies) closed under `/`-join, `parent`, `with_suffix` and a pattern below a
directory. A collection of paths is the set of terms its elements can be; iterating it yields
one of them. Substituting a parameter by the term a caller hands it is the term's evaluation, and
a part no code determines is a named hole. A name is a variable of the term, and substitution replaces every
occurrence of a variable by the same term: a parameter is one of the values its call hands it, and an element of a
collection, once the code binds it (`for ext in ["js", "mts"]`), one of the collection's terms each time the binding
takes one. So a term in which a variable of n values stands any number of times is at most n terms
(`f"{d}-{ext}/index.{ext}"` over `ext ∈ {js, mts}` is two, never four), distinct variables choose apart (the product
of their values), and a hole is a variable whose values no code says. A function that hands itself a path below its
parameter (`copy_tree(src / name)` for each `name` of `read_dir(src)`) extends the parameter at each call: over the
recursion it holds the least fixpoint of the extension, `X`, `X/*`, `X/*/*`, …, which is `X/**`, any number of parts
below what the first call hands (`**` holds none as well). An extension by a part the code does not decide (a pattern,
a hole) is held exactly; one written out (`sub`) is held by `**` too, the least pattern of the algebra that holds
`sub/sub/…`; a recursive call that hands the parameter itself adds nothing. A recursion is a cycle of the call graph, a
strongly connected component of it: a function that calls itself, or several that call each other in turn (`mirror`
lists a folder and hands each entry to `mirror_entry`, which hands a folder back to `mirror`). A walk around the cycle out
through the callers that hands each parameter of the value that parameter or a path below it extends the parameter as a
call of the function itself does, so over the cycle the parameter of each of its functions holds the least fixpoint below
what the first call into that function hands. The extension is the whole walk's: held exactly where each walk around the
cycle extends the parameter by one part the code does not decide, and by `**` where it extends it by more parts or by a
name written out. A run of parts each of which holds any one part (`*`) or any number (`**`) holds as many as its `*`s, or
more: `*/**` and `**/*` are one term, `**/*`, and `**/**` is `**`. The parts of a term are what lies between the `/`s it
writes, so a value between two of them is one part; `parent` drops exactly the last part
(`~/data/{name}` is in `~/data`), and of a term that is one value not said yet it is that value's
directory, `{p}/..`, taken once `p` is substituted: `parent` commutes with substitution (#284). A pattern below a directory (`D.glob("*/IO-*")`) is
the fiber of `D` over the predicate "matches the pattern": the part of the directory the pattern
holds. A listing of all of `D` (`D.iterdir()`, `D.glob("*")`) is the fiber over the predicate that
always holds, `D` itself, and each element it yields is `D/*`. So places on the disk are ordered by their terms, a
strict partial order: `p` lies in `q` where `q` is a folder and `p` lies below it, or `q` is a pattern and `p`, or a
folder `p` lies below, is one of the places it holds (`data/raw/{kind}/parts/` lies in `data/raw/`, `data/out.csv` in
`data/*.csv`). A part is held by the same part, by `*` (any one part: a name, a hole, a pattern of one part) or by a
pattern of one part that matches its name, and `**` holds any number of parts, none as well; a hole the code gives no
name is held only by a wildcard, since two of them are two values, and a file the code names holds nothing. Making or
writing a place changes what a listing of every place above it reads (writing `D/{k}/report.json` makes `D/{k}`, an
element of `D/*`). An element of a collection is also
what a function handed the collection to run on each element takes (`sorted(ps, key=lambda p: ..)`'s
`p`) and what a pick of it gives (`max(ps)`, `ps[0]`). A lookup `d[k]` in a table the code writes is
the value the key picks where the code decides `k`, and else the union of the values `d` holds. A
loop over a table goes over its keys (`for k in d`, `d.keys()`, `for (const k in d)`): its variable
is the union of the keys the code writes. An element of a listing has a name as well as a path
(`e.name`, `e.file_name()`), and that name joined below the directory listed is the element, `D/*`.
The empty path `""` names nothing: an input whose default is the empty path is the input alone, a
hole, never the place the empty term would be, and joined with more it keeps its place in the join
(`join(settings["raw"] ?? "", kind)` is `{}/{kind}`). It is the unit of a join on either side, after any
base (`PathBuf::new().join(x)` is `x`, `Path("x") / ""` is `x`), where it is written and where a caller hands
it: a join commutes with what is handed. A default is a term of the parameters of the function that
declares it, so what a caller hands is written into it as into any term there (`out or made(home)`
completes to the place `made(Path("work"))` names in place), and a call that hands nothing (`None`,
`undefined`) leaves the parameter to its default, as a call that leaves it out does. The step
up `..` names no file or folder of its own: `{p}/..` is the directory of `p`, decided once `p` is. A
path resolved against a base (`new URL(rel, base)`) starts at the base, as a join does. A path the code
changes in place is the term it holds after each change, as a name bound anew is (`p.push(x)` is
`p = p.join(x)`, `p.pop()` is `p = p.parent()`); a change the body may skip (in an arm) leaves it the
union of the term before and after the change, and a change it repeats (in a loop) as many times as
the code does not say: a join leaves it below the term before (`p/{…}`), a change of its extension or
name one of the two, since doing it again changes nothing more, and any other change a value not said.
A path taken within a base (`b.strip_prefix(a)`, `b.relative_to(a)`, `path.relative(a, b)`) is the left quotient of
the join: the term `b ⧵ a` for which `a.join(b ⧵ a) = b`. Where `b` is written as `a` with parts below it, `b ⧵ a` is
those parts (`notes/*` within `notes` is `*`); where `b` is `a`, the empty path; else it stays a quotient, a term of its
own with `b` and `a` in it, which substitution writes into as into any term and which is decided once its base is at
the front of `b`. A join at the same base cancels it, wherever the two meet: where the code writes the join, and where
a caller says the base and the path only after it was written (`{A}/{B ⧵ C}` with `a` said for both `A` and `C` is `b`).
A value with itself to fall back to is the value (`p.canonicalize().unwrap_or(p)` is `p`).
**In Atlas.** A place on the disk the code names only through a variable is drawn as the term it
evaluates to (`assets/regelingen/*/IO-*`), not as the variable (`m`). The root is traced to a
default or to a parameter wherever the code says it; what it cannot trace stays a hole in the
term, so the gap is visible. An input with a default (a parameter default, an environment
variable with a fallback, a command-line option) is the caller's to choose; a file found from
where the package's code lies ships with it. The code decides a place in the frame of the
function where the root becomes something it holds, a literal or a constant, which is where
`places` asks. A file the term decides to the last part is a `File`; one whose name it decides
below a directory it does not is that name under that directory, the hole kept in the term by
the name the code gives it, wherever in the term it stands: `File({$DATA_DIR}/report.txt)`. A
folder is placed as a file is: one whose name the term decides is that name under the directory it
does not (`{project}/.made/`, the folder `clear` removes as the parent of the report it names), and
one whose last part it leaves open, or whose last part is `..`, rests in the directory before the
first part it leaves open. A folder made for a file holds that file by its term
(`D/{x}/kind/` holds `D/{x}/kind/{id}.json`), so making it is a step towards the file, one place. Two
holes the code names differently are two directories, since nothing in the code says they are one;
a hole the code gives no name (an expression Atlas does not follow) is `{}`, never `*`, which is
a wildcard the code writes. The name a hole has is the name the code binds the value to, in the
function that binds it (`let folder = notes_folder()?` in `main` is `{main.folder}`), the first one,
which every later name of the value hands on, so one value is one hole however many names it passes
through. A binding is a name a function gives a value, as a parameter is (`analyze.dir`): two
functions that each bind a `file` hold two values, and two places. The places of a term are its terms once each of its
variables is chosen, each value where it is whole: one the function writes out in that function, one built from what
the callers hand once that is written in, so one binding a call hands in two arguments (`save(root / kind, kind)`) is one value in the callee too, and an element of what a caller hands
(`for p in ps`) ranges over every term the caller hands. Each binding is a variable of its own: two loops over one list
pair every element with every other, as their runs do, and two values the code keeps in step only by an index it
counts (`dirs[i]`, `names[i]`) are two variables, every combination a place. What a choice binds a name to
(`d = a if c else b`) is kept as its alternatives where the name stands. A recursion is completed to its fixpoint: where
the walk out through the callers goes into a cycle, a parameter a walk around the cycle extends is written in once, as
`{p}/**`, and the term goes on through the calls that leave the cycle and through the cycle's other functions, each met
once, never around the cycle again; so a walk of a tree is one place at every depth (`data/**/*`, each file in any
folder at any depth in `data/`), whether one function walks it or several in turn, never one place per level down to a
limit. A path taken within the folder it came from and joined back to that folder is the path it was taken from
(`root / note.relative_to(root)` reads the note listed), whichever function takes it and whichever joins it back; one
cut out of the path's text by its length is a value Atlas does not follow, a name of its own below the folder. A call is no
name of what it gives: a callee names an operation (`trim`, `new`, `TemporaryDirectory`), so a
call no name holds is `{}` in every language. A suffix a path is given (`with_suffix`,
`with_extension`) is part of the term, applied to what a caller hands once the caller says it,
as `parent` is. A pattern is the fiber below its directory, and what is read of what
it yields is the same place. A place the program names a place below is a directory (`D/*/IO-*/`,
which `glob` lists and `io_dir / "Metadata.xml"` reads in), so the listing and what is read in it
fold into one folder. Two routes meet on the disk where a place one makes or writes is, or lies in, a place the other
reads: what `unpack` makes in `data/raw/{kind}/` meets what `kinds` lists of `data/raw/`. The order is no line, since
an inclusion is no function of the code, and no coarser place, since that would drop the term: each place keeps its
own, and the order is a quotient of them, as a directory is of its files, by the folders and patterns the program
itself touches. The picture takes it as it takes the storage quotient: a place stands in the outermost place of its
order that the picture draws and has not opened, whatever the crowd of files. Closed, that place is one box that
stands for itself and what lies in it, where the routes meet; opened, it is a frame with the id of its box around its
own place and what stands in it, so refinement keeps what it does not refine. One file is one place, whatever operation touches it: the data read or
written, a test whether it is there, a copy or a move into it or out of it, its removal
(`File({main.folder}/note.json)` for the rename that moves a note in, the read and the `remove_file`
alike). The place is the term; its label says the term's patterns in words, from the
file up (`every *.xml in OW-bestanden/ in each folder in {base_dir}/`), and the term is under the
pointer. Words are a label, never an identity: two places are one when their terms are. What the
graph names a touched file by (`Touch.what`) is that term too, never a literal or an expression of
the call that touches it: a term written out in full is the place itself, however the code spells
it (`./.made/log.txt` is `.made/log.txt`), and a term with a hole keeps the names the code gives its
holes (`~/data/{name}`). The format an operation reads or writes (`read_csv` reads CSV, `savefig` writes PNG) is a
fact of the content, no part of the term: a file the term names is that term whatever the operation, so the file a
door's caller names is the hole of its parameter, `Disk(load.path)` for `pd.read_csv(path)` as `Disk(download.to)` for
`to.write_bytes(..)`, one construct drawn alike. Only a file no term of the code names (a stream handed in, a value
Atlas does not follow) is known by its format, `File(*.json)`, since nothing else is known of it; a pattern the term
does not write is never made of the format, which would claim every such file below it. So a library's function that writes a path another way without moving it is the
identity on terms: made absolute (`std::path::absolute`, `pathlib`'s `absolute` and `resolve`), resolved by the file system
(`std::fs::canonicalize`, `dunce::canonicalize`) or with its `.` and `..` taken out (`path_clean::clean`), it is the place it was handed (`knowledge::RUST_PATH_FUNCTIONS`, the pair
`spelled`). A loop of the program's own over a path's parts is code Atlas does not evaluate, and what it gives is not
said. A database opened on a file is named by that file's term, as any file is,
however the code builds its path (`Path("data") / kind / "counts.db"` and `f"data/{kind}/counts.db"`
are one place). A variable of the environment is one place however its lookup names it
(`os.environ["STORE"]`, `os.getenv(NAME)`, `process.env.STORE`, `process.env[NAME]` of a constant).
Its name is a term like any other, and the lookup a function of it that commutes with substitution,
as `parent` does: a lookup whose name a caller hands (`os.environ[name]`, `env::var(name)`,
`process.env[name]`) is the variable that caller names, written in by the substitution that completes
a path built from a parameter, never by one of its own, and with a default the code takes where the
variable is not set it is that input with its default once the name is said; a lookup whose name is an
element the code binds (`for name in ["REPORT", "LOG"]`) is each variable the collection names. A lookup
whose name no code decides names no variable. A route
is one in the same way, by what it serves: a set of methods at a path. `methods=["POST", "GET"]`,
`["GET", "POST"]` and `{"GET", "POST"}` are one set, and a registration for every method
(`app.all`) is the top of the set. Its label, `GET|POST /items`, writes the set in the order of
`knowledge::REQUEST_WAYS`; a request meets a route whose set holds its method, at its path.
**Where.** `paths.rs` (`Seg`, `join`, `place`, `folders`, `bound`, `each`, `chosen`, `substitute`, `with_suffix`,
`environment_named`, `looked_up`, `or_else`, `defaulted`, `Defaults`, `within`, `Seg::Within`, `Callers`, `Cycles`, `wildcards`, `served`, `serving`),
`model.rs` (`Route`, `Methods`, `Request`), the readers' `paths.rs` (`Eval::of`; Rust's `Eval::changed`), `flow.rs`
(`Touch::place`, `Touch::by_format`, `lies_in`, `Flow::lies_in`), `plan.js` (`pathWords`, `meetsOf` and `meet`; held by `orderings` in
`engine/tests/plans.mjs`), `knowledge.rs` (`PathFn`, `PathMethod::Within`, `ELEMENT_NAMES`,
`LISTING_ENTRIES`); the pairs `python/paths`, `places`, `kept`, `workbench`, `unset`, `opened`, `twice` (#324), `trees`
(#325, #345), `keys` (#352), `meets` (#381), `defaults` (#428, #427, #383, #350) and `formats` (#449).

### A function's return is its summary
**What.** What a function gives back is a term of its parameters, the same for every caller: its summary, the union of
the terms its `return`s evaluate to in its own frame. A call gives the summary with each parameter replaced by the term
the call hands it, and substitution composes: the summary of `g(f(x))` is `g`'s summary with `f`'s written in, which is
the term the two bodies make written as one expression. So how the code is factored moves no place: a path built through
a chain of helpers is the path built in place. The same holds for every expression written in a frame other than the one
that reads it: the value a constructor gives a field (a term of the constructor's parameters, which its callers complete),
a parameter's default, a constant a module keeps. A reader follows one frame's own expression to a bound of its own; a
value another frame gives is that frame's summary, followed from that frame's start, so the bound is a property of one
expression and never of how many functions a value passes through. A call back into a function whose summary is being
made (a recursion of returns) gives a value not followed there, a hole: the least fixpoint of a return through its own
function is not a term of the algebra (`root(p) = p ∪ root(p/..)` is every ancestor of `p`), and Atlas does not guess it.
A constructor is a function like any other: a struct's literal (`Shelf { root }`), a variant's (`Check::Tree(dir)`) and a
class's call (`Shelf(Path("drafts"))`, `new Shelf("drafts")`) are calls of the type's constructor, which hand each field
its value, and a field read back, of a struct by its name or of a variant by the pattern that takes it out
(`Check::Tree(d) =>`, `case Tree(d):`), is the constructor's summary of that field: what the constructor sets it to (its
parameter, or `Path("shelves") / name`), which its callers complete. Where the code says which call built the value (a
construction in the function that reads it, a name bound once to one, a function every return of which builds one), the
field is the summary written in at that call alone; where it does not (`self.root` of whatever value a method runs on),
at every call that builds one, each a condition of the place it names. A place is decided where the start of its path is
written: in the constructor where the constructor writes it, in the caller that handed it where the constructor holds what
it is handed.
**In Atlas.** A function's summary is made once per reading, the first time a call needs it, and every call writes into
it; reading a program costs each function's returns once, never once per caller.
**Where.** `paths.rs` (`Summaries`, `applied`), the readers' `paths.rs` (`Eval::handed_to` in Rust and TypeScript,
`Eval::given` in Python; the fields, defaults and constants each reads); the law `a_path_through_helpers_is_the_path_in_place`
(`engine/tests/common/mod.rs`, held in `pairs_python`, `pairs_rust` and `pairs_typescript`) (#396). A field: `Seg::Held`,
with the calls that built the value (`built_along`), completed in `Callers::of` through `Callers::holds`; Rust's
constructions (`Eval::constructions`), the readers' `Eval::built`; the laws
`a_field_holds_what_the_constructor_that_built_the_value_set` and `a_variant_s_field_taken_out_by_a_match_is_the_value_built_in`
(`engine/tests/pairs.rs`; #407, #395, #349).

### Places by the type that holds them
**What.** A quotient of the places by the program's type whose code builds each place's path: the
type a value of which holds its root (its field, `self.root`, also of a value whose type the code
says, `tmp.root`); else the type whose constructor takes it, as a constructor's parameter is its
class's (`Store.path`); else the type one of whose methods touches it, the type whose code goes to
the disk there (`Tmp::new` making its folder, `Environment::manifest` reading a library's manifest).
A library's types keep none of the program's places. It is a map from places to the program's types, defined where the
code says it and nowhere else; its fibers are the places each type keeps.
**In Atlas.** A type of the program that keeps places is a group of them, as a directory is a
group of files: closed, `Workbench · 7` stands for the files whose paths a `Workbench` builds;
opened, it splits into them, and they fold further into their directories. A place no type holds
is in no such group. The group is a quotient of the picture, never a fact of its own: the places
and their terms are the same with it closed or open, and two programs that keep the same files,
one through a type and one through bare paths, keep the same places (isomorphic is the same);
only the first draws the group, since only its code says the files belong together. The disk's order of the places
(Paths as terms) is a quotient of them as well, and two quotients draw one picture only where each block of the one lies
in one block of the other: a group holds a place that lies in another place of the program only where it holds the
outermost of them too. A type that reads the files below a folder the code lists by a bare path keeps those files out of
its group, and they stand in the folder's box: closed, the box stands for them; opened, they stand in its frame, and no
group's box stands for them as well.
**Where.** `paths.rs` (`place_calls`, the holder of a touch), `model.rs` (`Touch::holder`),
`flow.rs` (`Touch::place`, its coarse place), `plan.js` (`storageGroups`, the storage quotient, which `index.html` draws;
`foldGroups`: an opened group's places as the disk folds them); `orderings` in `engine/tests/plans.mjs` (the program
`plans/held-in-a-folder`); the pair `workbench`.

### The types of one home
**What.** A type's home is the smallest frame that holds every function that makes or takes a type of its family (One
fine plan, every picture its image). Home is a map from the program's own types to the frames of the code's hierarchy,
and its fibers are a quotient of them: the types that stand at one frame.
**In Atlas.** A library's types are one box because they are of one library; the program's own types are of the program,
and where each stands is its home. So the families at one home are one box where they are two or more, named by the frame
and counting its types: `vectormesh · 12 types` at the top of the overview, `components · 5 types` in an opened package.
It folds and opens as a library's box does (`V.open.libraries`, the box's name `~` and its frame), and one family at a home
is that family. A type no other package uses stays inside the package that uses it: the fold moves no type to
another frame. A home is a fact of the program, the same in every view, so the fold commutes with the fiber: in a focus the
box of a home holds those of its types the focus makes or takes, and is a box where they are of two families or more.
**Where.** `plan.js` (`HOMED`, at the end of `overviewBase`; the focus's star in `focusBase`); `homeFaults` in
`engine/tests/plans.mjs`, asked of every overview and focus the walk of the view state draws.

### Places by their kind
**What.** A quotient of the places of the world by the constructor each is made with (sentence 1): `File(path)` and what a
type keeps on the disk are the disk's, `Web(url)` the web's, `Global(name)` the globals'. The map is total on the places of
the world, so its quotient is the coarsest the world has: every other fold of places (the type that holds them, a folder,
the disk read where no file is named) lies in one of its classes.
**In Atlas.** The overview and a focus open at their coarsest, so a kind is one box that says how many places it stands
for, `Disk · 10`, until the reader opens it; opened, it is a frame around the boxes that stood for its places, each as the
folds below it draw it. A quotient of the places keeps the side: a kind the program reads and the same kind written are
two classes, `from Disk · 10` on the left and `into Disk · 4` on the right. Such a picture has no order between its
functions, so a place the code reads and writes stands on both sides, and is of its kind on each: what is read of it counts
in the one, what is written in the other. A kind of one place is that place, as a library
of one type is that type, and a kind one place already stands for (a database, split by its tables) is that group and no
second box. A route ends at a place and both its ends are visible (sentence 3), so a route draws its places as they
are and folds no kind. An outline says of a block which kinds its code touches, by the same map and with the same glyphs.
**Where.** `flow::Place::kind`, and `worldKindOf` in `plan.js`, which asks it of a place the page makes itself, held to be one
map by `engine/tests/outlines.rs`; `kindGroups`, drawn by `index.html`; opened in `V.open.places`; `worldKindFaults`
in `engine/tests/plans.mjs`, asked of every overview and focus the walk of the view state draws.

### A door keeps its place
**What.** The term algebra of places (Paths as terms) has operations that open a door at a term,
a value through which data reaches the place the term names (`TcpStream::connect(a)`,
`TcpListener::bind(a)`, `File::open(p)`), and operations that give a door at the same term (a
clone, the connections a listener accepts). The term of a door is the term it is opened at, and
substitution carries it as it carries a path: a door handed to a parameter is the door its caller
hands.
**In Atlas.** A library's type whose calls reach a place is a door to it (`design.md`, packages):
a socket, and a file once it is open. An operation on a door is at the place the door's term
evaluates to, wherever the door is handed: through parameters, `let`s, a pattern that takes it out
of a pair (`let (conn, _) = listener.accept()?`, `conn, _ = listener.accept()`), a loop over a
listener's connections, the function a Node server runs on each (`net.createServer((conn) =>
..)`). A file is read and written at the path it was opened at, never at the buffer an operation is
handed (`f.read_to_string(&mut text)` reads the file `f` is). Where the term is not made whole (a
route that reaches none of the callers that make it), an operation on a door the function opened
is named as the opening names its place, and one on a door it is handed by the name it is handed
by, never by what the operation moves. A door made without a place takes the
one the first call on it names (`s = socket.socket(); s.bind(address)`, `server.listen(port,
host)`).

Each operation that moves data through a door is a touch of its own at the door's place, whether
the function opened the door or was handed it; the opening is a touch where it moves data itself
(a connect, a file opened), and binding, listening and accepting are none. Were the operations
folded into the opening, what a function does would depend on where its door came from, and
writing a call out in its caller's body would change what the route does, against the effect
functor. How finely they are drawn is the view's quotient: one place on one side of a step is one
line, whatever operations reach it (#323, `decision`).

Each operation goes one way, a socket's as a file's: a receive reads and stands in the domain of its
step, a send writes and stands in its codomain, in every language, as its row of `SOCKET_OPS` says. So
a socket's read and a file's read are drawn alike, from the place. An opening goes the way its mode
says, and a door opened both ways (`open(p, "r+")`, `OpenOptions` that read and write) is drawn as
written: the place holds what it did not hold before. A connected stream is opened both ways, so
connecting writes. Node's `socket.end(data)` writes `data` and then ends the stream, a write as
`write(data)` is (#353, `decision`).

Node's descriptors and file handles are doors as Python's file objects and Rust's `File` are:
`fs.openSync(p, flags)` gives a descriptor and `fs.promises.open(p, flags)` a `FileHandle`, each at
`p` and opened the way its flags say. A descriptor handed to `fs.readFileSync(fd)` or `fs.writeSync(fd,
..)`, and a handle's `readFile`, `read`, `writeFile` and `write`, read and write that file. The touch
a door's operations go to is the one the call that opened it made, found by where that call is
written, never by its line: two doors opened on one line (`with open(a) as x, open(b, "w") as y`)
are two.

The place of a stream socket is the address of its listening end, the one address the code names
for it: the client names it in `connect`, the server in `bind` or `listen`, and each connection a
listener accepts is a door to it. So a client that writes to an address and a server that reads
there meet at one place, Network(address), as a request meets the route served at its host and
path. The peer of a server's connection is decided by no code and names no place. A socket's
address names its place as a URL's host does, written `host:port` (`127.0.0.1:7878`) whatever form
the code writes it in: a string, Python's pair `("127.0.0.1", 7878)`, Rust's
`SocketAddr::from(([127, 0, 0, 1], 7878))`, the port and the host Node is handed apart
(`net.createConnection(7878, "127.0.0.1")`). Where the code does not say the address (only the
environment holds it), the place stays a hole, as a path's does: the gap is the code's.
**Where.** `knowledge::SOCKET_OPS` names each operation of a socket in the three languages and the
way it goes; the doors and what keeps them are tables per language: `RUST_DOORS`, `RUST_DOOR_KEEPERS`,
`RUST_SOCKET_ADDRESSES`, `RUST_DOOR_TRAFFIC`, `RUST_ADDRESS_MAKERS`, `RUST_NAMED_ADDRESSES`,
`RUST_SAME_CALLS`; `PYTHON_DOORS`, `PYTHON_DOOR_PLACES`, `PYTHON_DOOR_KEEPERS`,
`PYTHON_FILE_TRAFFIC`; `NODE_DOORS`, `NODE_DOOR_PLACES`, `NODE_DOOR_KEEPERS`,
`NODE_SOCKET_ADDRESSES`, `NODE_LISTENERS`, `NODE_SENDS_FIRST`, `NODE_FILE_DOORS`, `NODE_FILE_TRAFFIC`.
`effects::boundary_rust`, `boundary` and `boundary_ts` give each operation its way. The readers'
`paths.rs` (Rust's `Eval::call`, `Eval::address`, `Eval::element`, `bound`; Python's `Eval::follow`,
`Eval::placed_later`, `Eval::element`; TypeScript's `Eval::call`, `Eval::address`,
`Eval::placed_later`, `Eval::served`) and `body.rs` (Rust's `chain_touches`, Python's `library` and
`crossed`, TypeScript's `crossed`; each reader's `opening`, through `body::MadeBy`; `Steps::goes_on`
and `Steps::mark_received` for whether a read is used); `effects::socket_address`; the pairs `sockets`
and `handles`, each in the three languages.

### Who makes a path whole: a monotone formula
**What.** A monotone Boolean formula over a set of atoms, in disjunctive normal form: a disjunction
of conjunctions, with no negation. A conjunction is a set of atoms (`a∧b = b∧a`, `a∧a = a`) and the
disjunction a set of conjunctions (`x∨y = y∨x`), so the formula is a set of sets. It holds at an
assignment when every atom of one of its conjunctions does. The empty conjunction is true: the unit
of `∧`. A conjunction that contains another holds only where the other does, so it adds nothing
(absorption, `a ∨ (a∧b) = a`): two formulas that hold at the same assignments are one formula, and
its canonical form is the set of its minimal conjunctions, none containing another. An atom that
stands only in a conjunction that contains another is no condition of the formula: no assignment
changes its value by it.
**In Atlas.** A touch whose path others make whole runs in a route only where they are on the
calls (pushforward, rule 5). The atoms are of two kinds, conditions of one kind on a route
(`Atom`): it reaches a caller whose call hands what makes the path whole, or it starts at an entry
whose users hand it. `Touch::by` is the formula: each conjunction a set of conditions that make the
path whole together (one caller set up the object whose field holds the root, another handed the
rest), any conjunction enough. The order the code is read in says nothing: `a&b` and `b&a` are one
conjunction, and two alternatives in either order one formula. Nor does how the value got there:
`Touch::by` is kept in its canonical form (`absorb`), so a conjunction beside one it contains (the
`lens` pair's `Roster.load&Roster.reread` beside `Roster.load`, a Roster reread from one `load`
built) is not written, and the callers the arrow of a step depends on are those of the minimal
conjunctions. Under a step of a route a condition holds where what ran before the step meets it,
and a route is its steps in call order (composition): what ran before a step is the calls that lead
there and, in each of their bodies, the steps before the one that leads there, with all they run.
Before is call order in a body, met with its choices and loops: a call ran before another when it
stands before it and no choice holds the two in different arms (the arms each call's site names,
`Site::arms`, so a choice inside an arm stands in that arm), and in a loop every call of the loop ran
before every call of it, whichever stands first, since a later round runs after the round before.
What ran is all that call may run, its overrides too. The engine's read-back of a function's arrow
(`flow::orders`) and the page's plan read this one order, and say the same places under each
occurrence of a route that starts at a function. A function's arrow stands in the contexts it is
called in: the chain that starts at it, with nothing above it and nothing before it, and each chain
of calls that leads to it, with the callers on it and what ran before it there. A function it calls
itself runs below it, where its body calls it, and is above it in no context: a set-up it runs counts
for what runs after it in its body and for nothing before (#359). So the arrow of a function holds
what its route, read occurrence by occurrence, does at places, and is exactly that for a function
nothing calls. A
caller that handed the rest hands it down the calls into the touch's function, so it holds only on
them; a caller that set up the object a method on the calls runs on (its calls reach a constructor
of that method's class) holds wherever it ran before, also in a step beside the calls (`main`
building the shelf in `open_shelf` and keeping its report in the step after), and only where the value the method runs on
may be one it built. That value is one the body names, and the body says which steps it may be made of: the steps that bind
its name and ran before the call, and those that make what each of them is handed, through every step. A name holds what
the binding nearest before the call made, and what one before it made where that one stands in an arm the call is not in,
up to a binding that runs whenever the call does; in a loop, where no binding in the loop runs before the call in the same
round, it holds in a later round what a binding after the call in the loop made in the round before, so the call is handed
each of them (`shelf = open_drafts()`, then in the loop `shelf.keep_report(..)` and `shelf = open_shelf()`: the report is
kept on both shelves). A set-up none of those steps runs built another object, and holds for nothing the call runs: of two
shelves set up before a read, the read on the drafts counts the drafts' set-up alone. Where the body does not say which
value it is (a parameter, a value its own code binds, a field of the value its method runs on), any set-up of the class
that ran before may have built it. A role one condition
plays is no part of the set: the graph says which a caller plays, as above, and the function a
request is from is kept beside it, in `Whole { asks, with }`, where the request is drawn.
Where two callers meet a path, the conjunction is the union of theirs (`Whole::and`), so the meet
keeps every condition of both, however many levels of callers hand the path up. Its unit is the
function the touch is in: every route that runs the touch reaches it, so `In(f)` there is the empty
conjunction, and only there; one level up, the caller that hands the path is a condition like any
other. A conjunction holds on a route only where one route meets every condition of it: a route starts at a function
and goes on in call order, so some function's route reaches each caller the conjunction names and is the entry whose users
it names. A completion whose conditions no route meets together (the folder a command sets an object up on, joined with
the rest only a test hands, to an object of its own) is a place of no route, and no touch: a literal a caller hands is a
place of the routes through that caller alone (#473). The graph's JSON writes each conjunction `a&b`, its conditions in order, an entry's users as
`users_of:e`, and the alternatives in order; a conjunction of one entry's users alone is written in
`users_of`. It reads them back once.
**Where.** `model.rs` (`Atom`, `Both`, `absorb`, `Touch::by`, `Touch::in_route`), `paths.rs` (`Whole`,
`Callers::of`, `place_calls`), `flow.rs` (`holds`, what ran before a call: `Ix::prior`, the memo's `Key`; the set-ups
that cannot have built the value a call runs on: `makers`, `receiver_makers`, `Ix::off`;
`along`; the contexts of an arrow: `contexts`, `in_every_context`), `plan.js` (`inRoute`, `before`,
`ranBefore`, `makersOf`, `receiverMakers`, `offAt`, and what a call in a loop is handed: `laterRounds`); the pairs
`handing`, `setup` and `order` (each in Python, Rust and TypeScript, `engine/tests/pairs.rs`), the programs
`plans/setup-in-a-loop` and `plans/setup-in-an-arm`, both in the three languages, and `engine/tests/ran_before.rs`, which holds the engine's reading and the page's
to one answer, and a function's arrow to what its route, written out occurrence by occurrence, does at places.

### Yoneda: what changed
**What.** An object is determined up to isomorphism by the arrows into it, `Hom(−, A)`, and
dually by the arrows out of it.
**In Atlas.** Between two revisions, a place or a type is changed when its direct arrows differ,
even when its name stays. A function is changed when its own arrow differs. An object that
disappears and one that appears with isomorphic direct relations are one object renamed, when
the match is unique. In a picture, Yoneda is applied to the quotient it draws: a closed box (a
part, a package, a family, a place that stands for others) is one object, and its own arrows are
those that cross its border. It is changed when they differ; what changes inside it without
reaching the border is counted beside it, not marked on it. A bundle is one line with its count
(rule 3), so a line both readings draw is changed when its count differs (`×2 → ×3`), and so are
the boxes at its ends.
A comparison is one graph, the union of the two readings, and a quotient is one map on its objects.
In the overview and in a focus, which box a type or a function stands in is therefore decided once,
on the union, and each reading is drawn through that one map: the libraries and the homes that fold,
the block of a class or a base a function stands in, and a type's home, the smallest package that
holds every function of the union that makes or takes it. A type both readings hold with the same
direct arrows then stands in one box and carries no mark, and a mark says that an arrow came or went,
never that a reading by itself would fold otherwise. A box says in each reading what that reading
holds of it: a library of which A holds one type and B two is one box, `mill · 1 type` in A and
`mill · 2 types` in B, changed where its lines are, with the type that came counted inside it.
A step of a body is the same in both when it makes the same call on values of the same types,
in the same order. Which step made a value is the arrow of that step, not of the one it goes to,
so a change before a step leaves it the same step: `raw = load(p)` becoming `raw = fetch(p)`
marks that step, never `smooth(raw)` after it, and `raw` is one value whose arrows in differ. A
step put in before another (`double(add_one(x))` where A had `double(x)`) is the only step
marked: the step after it is handed in each reading what that reading gives it. A place a caller
makes whole is the caller's arrow; a file named by a function's own parameter (`load.path`) is
named so whoever calls the function. A rename is an isomorphism of the typed arrows in and out:
`list[float] → float` is no `str → str`. A sum written in place is its variants, so it is renamed with them. `atlas-code changes` reads the same union along each route,
so the picture and the list hold the same marks, and it says each construct by the name the picture gives it
(`model::said`): a method with its class, an initializer as the call to its class, a type whose name another type of
the union shares with the fewest of its last modules that no other of that name stands in last (`orders.model.Frame`
beside `billing.model.Frame`), a sum written in place by its variants. `route`'s text and a finding say the same names.
One name said of two constructs points at neither.
**Where.** `atlas-code history`, `atlas-code changes A..B`, a vision beside the working tree (`atlas
mcp`'s `vision`); `diff::union`, `diff::reading`, `changes::between`; `plan.js` (`united`, `MAP`); `design.md` §4, L5. Held by
`engine/tests/arrows.rs`: on two readings of the same nodes, the marks are those of the direct arrows, and a node renamed is
one node; by `engine/tests/plans.rs`: the pictures of two readings are drawn through one map (`plans/two-readings`, and every
pair written well and with the shortcut); and by `engine/tests/one_name.rs`: the list names each construct as the page's
model draws it.

### Partial morphisms: a prophecy
**What.** A partial map is defined on part of its domain; a graph with some objects and arrows
marked "not built" is a graph together with a subgraph of what exists.
**In Atlas.** A prophecy is sketch code kept in the tree under the real ids, marked in each
language's form (Python's `@prophecy(..)`, Rust's `#[doc = "prophecy: .."]`, TypeScript's
`@prophecy` JSDoc tag): one construct, a flag on the node with its `supersedes`, `veiled` and
`sealed`. The graph holds the built part and the prophetized part in one picture; the arrows
from the built into the prophetized are the work still to do, and `supersedes` is an arrow from
the new object to the one it replaces. A prophecy is fulfilled when the marker is gone.
**Where.** `engine/src/prophecy.rs`, `Node::prophecy`; issue #26.

## Topology

### Gluing: zooming out
**What.** A quotient space glues the points an equivalence relates into one. Gluing is a pushout:
collapsing a part R of G onto a point b is the pushout of `G ← R → {b}`.
**In Atlas.** Zooming out glues each family of types into one point, one box. Of a library, what
lies beyond the fiber the project reaches is glued into the function at the fiber's border: that
function is one arrow, whose effects are all its code reaches inside the library. The fiber is
counted in calls, a round a call; a composition (a container's members, a field bound in two arms)
is the body of the step that calls it, so it stands at its caller's round and its members one call
further.
**Where.** `design.md` §0, "Zoom is a quotient on types"; `view::reached`. Held by `engine/tests/arrows.rs`: what the
program reaches at places is the same at every depth the library is read to.

### Fibers: one route
**What.** The fiber of a map over a point is everything that lies above that point.
**In Atlas.** Keeping one route, or one class, is the fiber over it of the map that groups;
opening a box puts its fiber in its place.
**Where.** `design.md` §0, "Filters are fibers".

### Fine and coarse
**What.** Topologies on a set are ordered from fine to coarse. A partition gives one: its open
sets are the unions of its blocks.
**In Atlas.** A zoom level divides the nodes into boxes, so each level is a topology on them.
Zooming in moves to a finer one and zooming out to a coarser one, so the picture stays the same
picture. The code's hierarchies say which levels exist: parts into packages into modules, a
route's steps into their bodies, families into their members. A zoom is the set of boxes that
are open, closed downwards; the boxes reached but not opened are the blocks of its partition.
Zooms in two hierarchies meet in their common refinement, so any combination of zooms is one
picture.
**Where.** `design.md` §0, and §1, "A view is data".

### The closed picture is the pushforward of the fine one
**What.** A graph with directed lines, a quiver `G`, and a partition `π` of its vertices with
quotient map `q`. The quotient quiver `G/π` has the blocks as vertices and, for each line of `G`,
a line from the block of its source to the block of its target; a line with both ends in one block
becomes a loop on that point. It is the coequalizer in reflexive graphs, so `q` is a morphism and
every morphism that is constant on the blocks factors through it once. Two lines of `G` with the same
ends in `G/π` are one line with multiplicity two, a bundle. The fiber of `q` over a block is the
part of `G` that collapsed into it, and opening the block puts back the fiber with its boundary:
each line between the fiber and the rest is joined again to the block of its end in the fiber.
**In Atlas.** The vertices of the finest picture are not places but values at a moment: a place
as one step leaves it, a value as the step that makes it hands it on, a call occurrence. The lines
run from the step that makes a value to the value and from the value to the steps that take it.
Every picture is `G/π` for the open boxes of its zoom. Six rules follow, and they decide what a
line or a box that appears or disappears means:

1. **A line without an image is a fault of the picture that lacks it.** The closed picture shows at
   least the image of every fine line that crosses its border. A line that the open box draws across its
   frame and the closed box did not is the closed box showing less than the pushforward, and the
   fault is in the closed picture. Which fine lines exist is the code's: the domain of a step is its
   parameters and what its body consumes (CLAUDE.md, sentence 2).
2. **A line inside a block is no line.** A line with both ends in one block is a loop, and the closed
   picture does not draw it. What the hidden elements of one box do to each other is not noise to be
   filtered but a fact of the fiber, shown when the box opens.
3. **Lines between two blocks are a bundle.** Fine lines with the same two blocks and the same
   channel (an effect of the step's own, a reached one, a value handed on, a call and nothing else)
   are one line that says how many it stands for, and opening splits it into the fine lines, each to
   the block of its end. Different channels between the same two boxes stay different lines. No line
   is left out because another joins the same boxes: a picture shows fewer lines only inside a block
   (rule 2) or through a filter the reader chooses and the picture names (by channel, or by box, the
   filter first).
4. **Reading back is no exception.** What a step makes and reads in the same box is a value inside
   the fiber, a vertex of its own; the place keeps the value as the box leaves it, in the codomain.
   The line from the place into the box that wrote it does not exist at a vertex that is a value at a
   moment. In the plan, a read inside a step of what that step's own writers wrote there is the value
   `X · in S`, made by those writers and taken by the reader, standing in the step's frame; closed, it
   is internal to the step. A closed step's reads of what it wrote itself are no read of the place, so
   the place keeps the side of what the step leaves there: a store that writes a table and counts its
   rows stands where its other end products stand. What it wrote is what it wrote at the places the route
   touches (rule 5): a helper that writes the path its caller makes whole writes that caller's file, not
   the file it names alone, so a read of the latter is no read back. A step's arrow stands in every context
   it is called in, and reads back what it reads back in any one of them (#217): the chain that starts at it,
   and each chain of calls that leads to it, with what ran before it there ("Who makes a path whole").
5. **Reach is computed on the fine graph.** Quotienting identifies vertices and can make a path that
   no fine path has (`a → b`, `c → d`, `b ≡ c` gives `[a] → [d]`). What a step reaches is the closure
   of its calls in the fine graph, drawn apart from its own arrow (sentence 6), and never read off a
   quotient. The fine graph is the graph of occurrences, not of functions: a place a caller makes whole
   (a path it hands down) is touched under a step only where that caller is on the calls that lead to
   the step, or below it. A helper that writes the path its caller hands writes, under each caller,
   that caller's file. A caller that set up the object whose field holds the root has done its part
   wherever it ran before the step, also in a step beside those calls ("Who makes a path whole").
6. **Places with the same incidence are one block.** The rule for lines holds for the vertices too: values
   that one closed step takes, that no step makes and that join nothing else, have the same neighbours
   (that step) and the same way (in), so they are one block of the quotient with a multiplicity `n`, drawn
   as a count on the step (`graph_of · +25 types`). Contracting a vertex of degree one into its neighbour
   leaves the picture the same up to homotopy, and the border of the step stays whole: each line is still
   counted, and opening the step splits the block into the values, each with its line. A value that
   another step takes or makes, a family that can be opened and the route's own values are not of the block,
   and neither is a value the body makes in a frame of its own by no step (a name it binds anew): it stands
   in that frame, the block's values stand beyond it, and closing the frame sends the two apart, so a block
   of both would not be the image of the closed picture's.

**Where.** `homeOf` and `madeAt` in `viewer/plan.js`, `addEdge` in `viewer/index.html`; `tools/pictures.py topology`
holds the open picture to the closed one.

### Refinement keeps what it does not refine
**What.** A finer partition refines a coarser one: each block of the finer lies in one block of the
coarser. The map `q` that sends a point to its block is the quotient map, and the coarse graph is
the image of the fine one under `q`: its points are the blocks, its lines the images of the fine
lines that join two different blocks. A line inside one block is gone from the coarse graph; no
other line is.
**In Atlas.** Opening a box takes the picture from `G/π` to `G/π′` with `π′` finer, and only the
box opened is split. Seven laws follow, the first six statements about two pictures, the one before and the
one after:

1. **Incidence.** Every line of the closed picture is the image under `q` of a line of the open
   one, and every line of the open one that leaves the box has an image that the closed picture draws
   (the pushforward above): opening takes no line away, and a line it adds across the frame is one the
   closed picture should have drawn.
2. **Containment.** A box that does not lie in the opened box stays in the box that held it. What
   lies inside the opened box is what `q` sends to it: the frame is the fiber of the closed box.
3. **Side.** A place of the world stands left, right or between by the coarsest picture that shows
   it. What the steps inside an opened step do at the place is that step's doing, and opening the
   step does not change the side.
4. **Moment.** A value stands at the moment its maker made it. The arrow of an opened step hands on
   at the moment the closed step did; the values made between its own steps are at moments inside
   it.
5. **Closing.** The picture is a function of the set of open boxes, not of the order they were
   opened in: closing the box draws the picture it was, and two openings commute.
6. **Reading.** A box's own arrow is the lines that cross its border. An opened step keeps them at
   its frame: what its call was handed and gave, and the result that goes on to its caller.
7. **Endpoints.** Every line the picture plans ends at a box it draws. A folded directory is that
   directory, whatever it is itself folded into, and a line planned to a box that is not drawn is a
   fault, not a smaller picture.

What the picture does not claim is where a box lies on the page: the layering (`elkjs`), the camera,
and which lines are pinned are presentation. The camera keeps the box opened where it stood on the
screen, at the zoom the reader chose. What is pinned is a set of boxes, and zoom carries it by `q`
like everything else: opening a pinned box pins its frame, the fiber of the box, so the lines that
crossed the box stay lit; closing the frame around a pinned box pins the box it closes into, its
image.

| Law | What it asks of the viewer | Where |
| --- | --- | --- |
| Incidence | a closed step is the block of the occurrences below it: its lines are the images of the fine lines that cross its border; the frame of an opened step has the id of the block, its own arrow (`o:`) is a point on the frame's border | `imageOf` |
| Containment | a box stands where the finest plan puts it: a value in the smallest frame that holds its users and its maker, a place of the world outside every step | `imageOf` (`homeOf`) |
| Side | the roles of a place are counted on the coarsest picture, where only the route is open | `coarsen`; `closing` in `engine/tests/plans.mjs` |
| Moment | a value has the moment of the occurrence that made it; a closed block hands on at its own | `madeAt`, `imageOf` |
| Closing | the picture is the image of the finest plan under the map the sets in `V.open` define, and nothing else | `plan`, `coarsen`; `closing` in `engine/tests/plans.mjs` |
| Reading | a call's hands and gives are applied to the step's own arrow as to its closed box | `stepMorphism` |
| Endpoints | `addEdge` records each line it cannot end (`atlasPicture.dropped`); the walk reports it | `addEdge`, `pictures.py walk` |
| Refinement | for every box that can be opened, the picture with it open is held to the one drawn (`atlasPicture.oracle`) | `refines`, `checkOpenings` |

| Decision of the picture | The principle behind it |
| --- | --- |
| a frame has the id of the closed box | a block of the finer partition is the fiber over a point of the coarser |
| the steps of a body stand in their frame, in call order | composition is call order; a route is a composite |
| a place of the world is no part of the code's hierarchy and stays outside a package, part or step that shows it | a place is an object, a package is a block of the partition of functions; `q` moves functions only |
| memory made and used inside a step lives inside its frame | an object between two arrows of a composite is internal to it |
| what a step takes from beyond it stands outside its frame | the domain of a composite is the domain of its first arrow |
| a choice is a frame of its own, its branches inside; a choice inside an arm beside other steps is a frame in that branch, one that is the whole arm is branches of the frame around it | a coproduct is one object whose arms are its injections; an arm is a composite, and `A + (B + C) = A + B + C` (`alternatives` in `engine/tests/plans.mjs`) |
| files fold into the directories that hold them, one box per side their files stand on; directories nested in one another that hold the same files are one box, drawn as the deepest, and opening it opens them all; opening a directory refines the fold | the disk is a tree, and a fold is its quotient by directory, met with the side; directories with the same files are one block of that quotient, so the box is one class and opens as one (`foldDirs`, held by `plans.mjs` and `pictures.py topology`) |
| a dotted line joins the packages whose code calls each other, whatever data also joins them; opened, it refines to what inside is called, down to the function's own box | the calls are a relation, and a quotient of a relation keeps its image; a line drawn only where another is absent is no relation and would come back on opening |
| a type with parts is a family frame; its parts stand inside it opened | zoom by composition is a quotient by the relation "is a part of" |
| a type of a library stands in its library's frame, open until the reader closes it into one box; the overview stands one fold above the finest level the code writes | the library is the coarsest level of the lattice library › array type › dtype › rank family › shape, each a quotient of the next (A library's types stand in their library) |
| the overview draws a type once, the box that what makes it and what takes it share, at every zoom of the packages | the routes of an overview have no order between them, so a value has no moment there: its identity is its type |
| the layers of a route run left to right, entry to places reached | a graph without cycles can be drawn in layers (presentation, no claim) |

A closed step takes what its body takes from beyond it (a field of the receiver, a library's
value) as well as the types of its signature: the domain of a composite is the domain of its
first arrows, so opening the step draws no line across its frame that the closed box did not. A
value no step makes is its type from beyond; two of one kind that one step takes (`consume(a, b)`,
`report(c: Circle, q: Square)`) are two values, each by the name that holds it, also once their
family closes them into one box, and a value a step made keeps its name in its moment and in its
family's frame. A route's parameters are such values, there at the route's start: its own arrow
takes them by their names, and a step handed one by its name takes the same value. The route of an
exported class is its doors, its public methods, with no order between them: each runs on the
caller's instance, one value of the class from beyond (no name, no moment), and what the constructor
door builds goes back to the caller. A door takes its parameters as a route takes its own, by their names, and the
parameters of two doors are two values: each door is called by itself. A closed family holds its kinds (a subclass stands in its base
until the family is opened); a part of a type is structure of its owner, a box of its own in the
owner's frame, and the values of the part's type stand on their own (#39).
**Where.** `plan`, `imageOf` and `refines` in `viewer/plan.js`, the camera in `viewer/index.html`;
`tools/pictures.py topology`; `engine/tests/plans.rs`.

### One fine plan, every picture its image
**What.** A quotient is not computed from what is drawn of it. A map `q: G → G/π` is defined on the
fine graph `G`, and the coarse graph is its image: its objects are the blocks, its arrows the images
of the arrows of `G`, and an arrow whose two ends lie in one block is gone. Every notion the coarse
graph needs (where an object stands, which side it is on, when it was made) is a function of `G` and
`q`, so two coarse graphs of one `G` are images of one thing, and refining `q` can only split.
**In Atlas.** A route has one finest plan `F`, built once from the code and independent of what is
open:

- every call of the route is an *occurrence* (a step key, its path through the route), opened to
  all its calls; an occurrence with calls has a frame and its own arrow, one without is a pill. A call into a
  function the route is already inside stays closed, since the frame it would open is the one it stands in: it is a
  closed step, no pill without calls, so it takes what its call hands it and gives what its call gives, its own touches
  solid and what its function reaches beyond them dashed, and none of the values its body makes, which are drawn in the
  frame it stands in. Building
  a class runs the initializer along its order (Method resolution order), so the step that builds it
  opens into that body and never into the class's methods, and building the class is no call of it,
  also inside the route of that class. An initializer another one calls (`super(text)`) builds nothing:
  it fills in the value its caller builds. An override in a dispatch runs on the value its call runs on
  and takes what the call hands it, at the place its own signature has it: what the dispatch takes
  crosses its frame to the override, as to any step inside;
- every value is an identity `(type, name, moment)`: the type it has, the name that holds it, and
  the occurrence (or choice) that made it; two values of one type at one moment are two; a route's
  parameters are values with their names at the route's start. A name holds one value: one that
  holds a sum holds the sum, whichever variants the reader lists of it (Coproducts), one a
  constructor fills holds what it builds, and a name handed on holds what the body last gave it. A
  name is read by the binding visible where it is used: a name bound again (shadowed, in a block,
  in an arm) holds another value, as a second name would, and a name bound to another through what
  hands a value on unchanged (`let record: Record = result?`) holds that one's value;
- every place of the world is at its concrete place (a path, a table, a command); what a step reads
  back of what it wrote there is a value at a moment inside the step (rule 4). A place named by a
  value an object holds is one place wherever it is reached: a method runs on an instance its class's
  constructor built, so `self.path` in a method and `path` in a helper it hands it to are both
  `Disk(Store.path)`. A module's global holds what rests in its place, `Global(m.df)`; a step its body
  hands it to takes it there, no value from beyond, until a step of the body makes it anew. A figure a
  library draws on rests in that figure (`Figure`) until something saves or shows it, and a notebook shows
  each figure its cells make on the screen (`Figure 1`). A figure rests in what holds it, as a place named
  by a value does, through the fields that hold it: one a method keeps in a field of the value it runs on
  (the fields the binding that makes it sets, `self.fig, self.ax = plt.subplots()`) is that value's, so
  every step that runs on the value draws on the one figure it holds, whichever of them makes it
  (`create_figure` only where `self.fig is None`); one a call makes and no value beyond it holds is that
  call's own, and two calls make two, also two in one body (`fig, ax = plt.subplots(); other, bx = plt.subplots()`). A value a body sets such a field of to what another value holds
  there (`other.fig = self.fig`, or `self.fig = fig` in a method its call hands the other's figure to) is
  that one's put, a lens's: from then on it holds the figure the other holds, and so does every value made
  anew of it. The code names the field it sets (`Node::sets`), so a field that holds no figure lends none
  (`other.title = self.title`), and the field each argument of a call reads of the value it hands (`Held::through`), so a
  parameter filled through one is that projection: `self.fig = fig` in a `take` its call hands `self.title` sets the field
  to the title, and lends none. A method called on a part of a value (`self.left.line(..)`) runs on the value through the
  field it reads: a figure it keeps in the value it runs on rests in that part, so two parts hold two figures
  (`board.left`, `board.right`), and a change made through the part makes the value anew. A part holds a figure as a value
  does, by the class its owner's field holds (`Node::holds`: a board's `right` holds a Chart, which keeps its figure in `fig`
  and `ax`): `self.right.take(self.left.fig, self.left.ax)` sets the right part's fields to the left part's, so from then on
  the right part holds the figure the left one holds, and so does a parameter filled through a part (`other` of
  `self.left.lend(self.right)` is the board's `right`, and `other.take(self.fig, self.ax)` lends the same). A step that changes
  such a parameter changes the part's owner, which its call gives anew, and no value of the parameter's type of its own:
  `lender.lend(self.left)` makes the board anew, its left part holding the lender's figure, also beyond the cut. Each binding that
  makes a figure is a figure the value holds: a class whose methods keep figures under two bindings (`self.fig, self.ax =
  plt.subplots()` and `self.res_fig, self.res_ax = plt.subplots()`) holds two, each named by the first field its binding sets
  (`fit.fig`, `fit.res_fig`), and a class that keeps one names none. A figure made in an arm that a condition decides by a
  field of the slot it is made in is that slot's figure made sure of: the slot keeps what it holds, its own or one lent to it
  (`if self.ax is None: self.create_figure()`, the condition in the step's body or in a body that calls it on the same
  value). One made otherwise is made anew, the slot's own, which the slot holds from then on, put over one lent to it: under
  `if self.ax is None`, `self.res_fig, self.res_ax = plt.subplots()` makes the residuals' figure whatever `res_ax` holds. The
  condition names the field it tests (`Node::tests`); without a lend the two readings name the one figure the slot holds.
  A part set to a whole value (`self.left = left`) is that
  value, a lens's put (`get_left(put_left(c, b)) = c`): what the value holds the part holds, and a figure lent to either is
  lent to both, so a chart that holds a figure, set into a board's part, draws there on the figure it made. A figure is one
  figure wherever what holds it is reached, and is named where it is made, by the value that holds it there and the part
  (`Chart · left` made by `left.line(..)`, `Board · board.left` made by the board's `self.left.line(..)`);
- a step's own arrow is its witness at its border: its signature and its own touches, the lines that
  cross its frame. An opened step draws it as a point on the frame's right edge, not as a step beside
  its steps: a value its call is handed crosses the frame to the step inside that takes it (the value
  its signature takes by no name is the parameter a step inside takes by its name), and the
  point keeps what the body itself takes and what it gives back, at the step's moment. What the body's
  own code uses outside its steps (a print, a condition, a format, what it returns, what it keeps in a
  field of a value, a lens's put: `self.left = Chart("left")` in an initializer), of a value a step
  inside made or one it is handed, is a line from that value to the point, also where a step inside
  takes the value too: the line lies inside the frame, so it is internal to the closed step (rule 2)
  and the value stands in the step's frame. A value no line takes says that the body drops it; the
  map draws fewer facts by zoom, never by leaving one out. Of what the
  body's steps make, what it gives back is what no step of the code among them takes and is of a type
  its signature gives as its language reads the type (its result, or the error of `T + E`; what the body returns as a call
  gives it is of a shaped array's type in any shape of that array type, since dtype and shape refine the language's type:
  Shapes and their rank): a value built only to be handed into another
  step (`Row(Reading(line))`) is that step's, and a body that gives back a number gives back none of the
  values its steps make, which it uses, if at all, by its own code, nor does one that gives back a collection of pairs
  (`Vec<(String, Vec<Where>)>` gives back pairs, no `Where`). A value handed into a
  library's operation goes on in what the operation gives, and is the operation's only where that
  is; what a function written in place gives back, as its expression or by a `return` of its own (`(t) => { return
  t.drawn(); }` is `(t) => t.drawn()`), goes where its result goes, so handed to such an operation it goes on in
  what the operation gives (`.map(|t| t.drawn()).collect()`). A result of no type of the code's goes back to the step that called it unless another step of
  the caller takes it, which it then reaches as a value. Going back, it is one line labelled by the
  name that holds it, and no value beside it: the caller's own arrow is a point on its border, no
  step, and `done = finished(..); if done:` is `if finished(..):` with a name. A call is
  handed the values the names in its arguments hold: `f(x.name)` is handed `x`, since the projection
  `.name` is no occurrence but glued into the call, whose arrow is `f ∘ π_name` with domain `X`; beside
  `x` the call keeps `π_name`, the field the argument reads, since `f ∘ π_name` and `f ∘ π_fig` are two
  arrows (`Held::through`, through the fields it is reached by, as `Set::of` names one), and
  `f(self.path)` is handed the instance the method runs on; a nested call that is a step of its own
  takes its names itself, and the call around it is handed what it gives. A library's operation that
  is a step carries the value it gives, by the name or the names the body binds it to (`with X as con`
  as `con = X`, `a, b = f(..)` each part), of whatever type; what it touches at a place stays its
  caller's own touch, so naming its result changes no line to the place. A copy makes its value anew
  (`board = copy.copy(board)`), and a method called on a library's value is that library's operation
  also where its types do not list it. A projection bound to a name first is still the projection
  (`width = settings.width; f(width)` hands `settings` through its field `width`, as `f(settings.width)` does, and
  `f = self.fig; other.fig = f` sets the field to `fig` of the instance; names bound in turn compose, `a = self.size; w =
  a.width` is `size.width`, and a binding written as as many parts as its value binds each name to its part, `fig, ax =
  self.fig, self.ax`), a lookup by a key among them (`row = table[k]`
  hands `table`, the lens the key chooses), and so is that lookup where the language's library writes it as a call,
  isomorphic to the subscript and made partial or total by a default (`xs.first()` and `xs.get(0)` in Rust, `xs.at(0)`
  and a `Map`'s `m.get(k)` in TypeScript, `d.get(k)`, `d.get(k, default)` and `next(iter(xs))` in Python, by the
  collections `knowledge::Lookup` names: the prism the lens is where the part may be missing, with the default the
  other part it hands), and so is any value a body binds without a step: a
  pattern that takes a value apart (`const [year, month] = fields` hands `fields`), a name a
  `case` pattern binds (a part of what the `match` takes apart, through the variant the case matches, a
  prism), an element of a loop that is no step (`for s, t in rows`), an element a method hands the
  closure or the function it is given (`g.nodes.iter().map(|n| ..)` hands `g`, and inside it
  `n.touches.iter().chain(&n.instead).map(Touch::drawn)` hands `g` as well: what `chain` goes on with
  is part of what it is handed, an element of either; the closure's name is that element, of the class
  a loop's name over the same value is, so `.map(|t| t.drawn())` is `Touch::drawn` as `for t in ..`
  makes it, and `touches.map((t) => t.drawn())` hands `touches`), what operators compute of names
  (`bottom = height - margin`), what each arm of a choice sets a name to (`let unit;
  if (..) unit = KELVIN; else unit = CELSIUS`). A change made through one changes its owner, a lens's
  put. A parameter is such a name: inside an opened step it holds the value its call hands it, not a
  caller's value of its name or the latest of its type, and where the plan cannot say which, it is still
  a value of that body, in its frame, never one from beyond the route: what comes from beyond the route
  is what its caller holds, its parameters and the instance of a class route. The call hands each
  value to the parameter its argument fills, as the call writes it, whatever its type: the value it runs
  on to the receiver (also the first argument of a method called through its class or path), an
  argument by its place to the parameter at that place after the receiver, one by its name to the
  parameter of that name; a spread to each parameter from its place on, a spread of names to each one
  the call writes no argument for. A parameter holds every value its argument hands (`f(a.x + b.y)`),
  and none where its argument hands no value (a literal, a constant) or the call writes none for it,
  where it holds its default. A parameter the call fills through a projection (`finished(job,
  settings.mode)`) is still the projection, so the steps inside are handed `settings`, and a
  signature's type stands for what a parameter holds only where the call does not say what fills it:
  never for one it writes an argument for. A value
  of no type of the code's is one where a step makes it, so a parameter of no type of the code's
  (`path: &Path`) holds one only where its call fills it with one, a value a step made or a projection
  of one: a literal fills it with none, and the route's own, which no code of the program fills, hold
  none. A name a body binds by a literal of a type of the code's (`let mut held = vec![]`, `items: list[Item] = []`)
  holds a value the body makes itself, in its frame, as the call handed nothing it is isomorphic to makes it
  (`Vec::new()`, `list()`). A name a body binds by any other expression (`mask = samples.abs() > 0`,
  `let total = a + b`), whatever it reads, where that is no name, no step's result and no part of either, which
  hold their values, and no function written in place, is the body's own name too: a local is bound by the body's
  own code, the same in every language, and is never a module's name; the graph says which names a body binds so
  (`Node::binds`). Where the language's own code computes that value of names with no call (an operator, a
  display of several values, a format: `bottom = height - margin`, `both = [first, second]`, `f"{a}"`), the value
  has no moment of its own: an operator is the language's operation handed its parts (`a - b` is `a.__sub__(b)`,
  `Sub::sub(a, b)`), no occurrence, and binding its result to a name adds no arrow. So the name stands for the
  names it is computed of: `gap = first.db - second.db; draw(gap)` is `draw(first.db - second.db)`, and a step
  handed `gap` is handed `first` and `second`, whatever the type of `gap`. The body's own code reads them where it
  reads the name, as it reads a projection's root, never where it binds it: the binding is no use, so the route
  that binds `gap` and hands it to `draw` takes no line of its own from `first` and `second`, as the route that
  writes the expression in `draw`'s call takes none (#343). Where the name holds a value of its own instead (a step
  made it anew), the code that computes the value reads its operands where it is written. A name a step changes in
  place holds such a value from its binding on, and stands for nothing: the step calls a method that changes what it
  runs on (`both.append(second)`, `both.push(second)`) or a function that changes what it is handed (`add(both,
  second)`, in Rust lent as `&mut`: `add(&mut both, second)`). A
  change in place is the name bound anew, as it is of a path (`p.push(x)` is `p = p.join(x)`), so the binding is a
  value: `both = [first]; both.append(second); show(both)` makes the list where it binds it, reading `first` there,
  the change is handed that list and `second` and makes the list anew, and `show` takes what the change made, never
  `first`. Where the change runs in one arm or in a loop, the name stands for nothing either, as a path changed there
  is no longer the term before alone (#327): the binding is a value, the change makes it anew, and what the arms make
  of it is one value at the choice's moment, as it is of a value a step made (#355). A change of a part is a change of
  the whole, a lens's put, so a change of a part a subscript or a lookup picks changes the collection in place, also
  through a name bound to the part (`row = rows[0]; row.append(level)`, `let row = &mut rows[0]; row.push(level)`): the
  change is handed the collection and makes it anew, and where the collection is a value its module keeps, the change
  is a write of that value (#374). A choice among them is the body's
  choice, and a part a call makes (`samples.abs()`) is that call's value, which the name keeps (#328). What an
  opened step changes of a value it was handed goes out at its border as what its steps made of it;
- a step that can fail has the codomain `T + E`: the error is a value its constructor makes in the arm
  that raises it, the step's border hands it on with its result, and a call that does not catch it
  hands it on to its own caller. Python's propagation and Rust's `?` are one form, no choice. An error
  is a value of the plan where the code says it is one, whatever library its type is of: where the
  code builds it to raise (`raise RuntimeError(..)`, `throw new Error(..)`, `Err(Error::Empty)`), where
  a `?` hands on what a call fails with (converted to the function's error type, glued into the step
  as a projection is), and where a handler takes it. A `?` written in the body's own code, in no step
  (`Ok(fs::read_to_string(p)?.lines()..)`), is handed on by the body's own arrow, at the step's moment.
  An error a library may raise that the code neither builds, hands on nor catches, the code does not
  say, and it is no value. The errors the arms of one choice hand on are one value at the choice's
  moment, and an opened step takes each error its steps hand on that none of them takes. A call whose
  signature gives its error in the sum it gives (`Result<T, E>`) and that hands no error on gives the
  sum, at the step's moment, also in an arm: what takes its result takes its error with it
  (`store.save_rates(base, rates::fetch(..))`), and a body it is handed to takes the sum apart, its
  steps a variant (`Ok(body) =>`), its own code the error (`Err(e) =>`).

What the reader has open is the map `q`, nothing else: an occurrence goes to its outermost closed
ancestor (or to itself), a type to the box its family stands in (`placeOfType`), a world place to its
group, its fold, or itself, a value's moment to the occurrence it goes to, and the steps that only
parse the command line to the entry. The closed picture is `F/q`:

- a closed step's domain is the places that the occurrences below it take and no occurrence below it
  makes; its codomain is what its own arrow hands on and what the occurrences below it write. This is
  the domain of the composite, "the parameters plus what the body consumes" (the second sentence),
  not the signature alone. A line comes from the step itself when its own arrow supplies it and
  reaches through it otherwise (the sixth sentence);
- a place made and taken inside one block is internal to it and is not drawn. The arms of a choice make
  one value at the choice's moment, the value it hands on past it: what two of its arms make, by a
  step or by the body's own code (`let out = match f { "csv" => String::from(..), _ => format!(..) }`;
  the variants of a sum are one value of it), or what one arm makes anew of a value named before the
  choice, which the other arms keep. What one arm makes and uses itself is its maker's, and no step of
  another arm takes it: a run goes through one arm. A choice inside an arm is a maker in that arm, as a step of it is:
  what it hands on past itself goes on past the choice around it by the same rule, and an error goes on past every choice of
  the body (#357). A step that is itself a choice (a call into a family, which runs
  one of the overrides) makes it at a moment inside the step, and hands on a value of its own at its
  own moment, so what its overrides make is internal to it and what it hands on is not;
- the families are taken on the route's fiber, the types its plan holds (saturation: the fiber first,
  then the quotient): a type stands in its kind where the plan holds another type of that kind, so a
  route draws the same whatever other routes do, and an opened family holds, for a value, the kinds
  that value can be;
- fine lines of one channel between the same two boxes are one line that says how many it stands for
  (`×n` on the line, its stroke thicker); opening the box splits it into the fine lines. A channel is
  what the line says: data the step moves itself, data it reaches through a step it calls, a call, a
  result handed back. A closed step that writes a place itself and through a step it calls draws two
  lines to it, one solid and one dashed;
- sibling steps that draw the same lines on `F` (the same places, versions and channels) are one pill,
  and each of its lines stands for the lines of all of them. The merge is decided on `F`, not on the
  picture, so opening a family, a group or a directory never splits a pill it did not open. A call is a
  line as data is, so siblings are one pill only where they call the same steps and are called by the
  same ones, and a call to a member is a call to the pill it joined: the merge is a quotient of the
  picture's steps, and like every quotient it keeps the image of each line, both ends a box;
- where a box stands is decided on `F`: a value stands in the smallest frame that holds all its users
  and its maker (a choice; for a value the body binds by its own code, the body's frame, or the choice whose arm binds
  it; the route frame when nothing in the plan makes it), a place of the world stands
  outside the steps that show it. The block is its image, so no box moves into or out of a frame by
  being opened;
- which side a place of the world stands on is decided on the coarsest picture, `F/q₀` with only the
  route open, and carried by `q` to every finer one;
- the quotient of the storage (the disk by its files, a database by its tables) and the fold of the
  disk by directory are taken on the places of `F`, so they are the same at every zoom of the steps.
  They keep the side: places of one group or directory that stand on different sides are different
  classes, `from X` on the left and `into X` on the right. The quotient is the meet of the grouping
  with the side, saturated by it, so a group never stands between steps that its places do not stand
  between, and opening it never moves a place to another side;
- the plan is unfolded as deep as its budget allows (`FINE_BUDGET`, some thousands of occurrences). An
  occurrence beyond the cut stands for the image of its whole body: the body unfolded one level, each
  of its calls cut in turn, planned and closed by the same construction as every closed step. Closing
  is a composite of closings (closing a step's calls and then the step is closing the step), so this
  is the image of the body unfolded to its leaves, made without unfolding it, once for each function,
  call and set of callers that make its paths whole. Planned by itself, a body does not know its
  caller's values: a value it takes by a name it did not make is the caller's value of that name where
  the caller has one, else the latest of its kind the body made, else one its body binds out of the
  plan's sight, which the caller does not see either; a name its function does not declare (a module's
  constant) is what the module holds, from beyond, as it is with the step open. A function declares its parameters and
  the names its body binds, by a step or by its own code (a literal, any expression no step makes), none of them from
  beyond. A value it takes by a name its caller holds is the caller's to say: from beyond where the caller's value is,
  and only then does it count among the values of one kind from beyond that keep their names. The image depends on the
  callers that make its paths whole and on which of the functions its body calls are on the path, which stay closed. What its border hands
  on is what it hands on open: an error as an error, a result of no type back to its caller, a value
  of no type by its name; and the types its body holds are the route's fiber, as they are open. The cut
  changes how much of `F` is held, never its picture, and opening a cut step refines as opening any step
  does: the picture it opens to, planned anew, maps onto the one it was cut in. A route closed at its
  cut is therefore its finest plan closed, line for line, and this holds by construction only where
  the body planned by itself differs from the body in place by nothing but what its call hands it:
  each value the call hands is one value from beyond, bound by the caller as the opened step's border
  binds it. The instance a method runs on is one such value, whichever class the method that takes it
  is written in (a base the method resolution order or `super()` reaches, `Base.f(self)`), so one
  function (`runsOn`) says which instance a box runs on, for an opened step, a step beyond the cut and a
  leaf alike, as what a step before it made of that instance anew. A parameter its call fills with no
  value holds none in each override the call into a family runs, whatever the override's signature
  names it (behavioural subtyping: an override takes what its call hands). The fold of the command
  line is a quotient of the entry, and the cut commutes with it: a cut step whose body parses the
  command line counts, under the fold, the fine lines of what the parse made, as the route's own image
  does (`cutArrow`).

The overview, a view with no route, is the image of a fine plan `F₀` of its own, built by the same
`imageOf`. It has no route, so no order between its arrows and no moments: a value's identity is its
type, drawn once. `F₀` is the graph of generators:

- every function of the code is an occurrence with its own arrow (sentence 6: a package shows what its
  own code does, not what it reaches through another package), in the package that holds it, the
  smallest the overview opens to (a module); its frames are the code's hierarchy, parts, packages and
  subpackages;
- a type of data that the code makes or takes is one place, from each function that makes it (gives
  it back, builds it, changes it) to each that takes it: a function's codomain is what it gives back
  (sentence 2), whether or not another function of the code takes it. Its home is the smallest package
  that holds all of them, so a type no other package uses is internal to the one that uses it. The
  picture draws a family as one box, and a library closed as one box, so the home is that of the block:
  every function that makes or takes a type of its family, or of its library where that is a box of its
  own (A library's types stand in their library);
- every place of the world is at its concrete place, from or to each function whose own code touches
  it; between parts, a route served over HTTP comes in through its part's place and a request to
  another part's routes goes out to that part's;
- a call from one function to another is a line of its own channel (rule 3). Building a class is a
  call of its initializer; a class built from its fields runs no code, and building it is the line to
  the type it makes.

What is open is the map `q`, as on a route: a function goes to its outermost closed package or part.
A type whose home is a closed package, or lies inside it, is internal to it and on no border, and a
type that is drawn stands in the innermost package drawn on the way to its home; any other line between a function and a type or a place is one line of its block, counting the fine
lines it stands for, all of them its own. A call goes from the caller's block to the callee's, and is
internal to a block that holds both. So a package that makes a type another package takes, and takes
it itself, draws both lines: the line into it is the image of its own taking, and a picture without
it would gain the line when the package is opened. A closed package with no line still stands, so
that it can be opened. Below a module the hierarchy goes on, by class and by base class (Currying: a
class is the arrow it carries): it is taken of the functions that stand in the plan, and a type's home
is the smallest block, package, base or class, that holds every function that makes or takes a type of
its family. Without the test code, `F₀` is built on the fiber of the code where it is no
test code (A filter: the program without its test code), and is the fiber of the `F₀` with it: each
line of a touch carries the formula of who makes its path whole, so the fiber can be taken on the
plan too, the hierarchy below a module taken of the fiber after it, and both ways give one plan.

A focus, the overview with a set `U` of its blocks singled out (shift-click), is a fiber of `F₀`, not a
construction of its own. A block of `F₀` is a package, a class, a base class with the classes that keep
its promise, or a function: whatever `F₀` draws as one box can be in focus, and the rule below reads the same for each
("package" stands for the block). Beside a class or a function in focus, the other blocks of its package that hold functions are
blocks of the rest; a function in none of them is a box of its own there, beside the focus, since it has nothing to open.

A class with a block names that block, and a method that stands outside it is a function beside the focus as any other: one that
another module writes, and one that the class only declares, which runs no body. A class that `F₀` draws no block of names its
functions, each a box of `F₀`: a class of one function is that function (Currying), and one whose functions stand one by one in
the modules that write them is those.

A focus is the set `U`, whatever names it was given by, so shift-click asks the set (`putInFocus`). A block inside `U` is
in focus already, one of several blocks of `U` or a block below one of them, and naming it can only mean it alone: the
focus narrows to it. The block that is all of `U` is let go, and with it the focus. A block of the rest is added, and so is
a block around some of `U`, which then stands for those inside it.

A name that is a block of `F₀` names itself, always: it is what the reader points at, and its box is called so. So the module
`fares.table` beside a module of constants `fares.limits` names its own block, though its code is all the code of `fares`: a
module without code is a block of the hierarchy as well, and `fares` is made of the two. The focus on either name draws the
same functions, with the same lines to the same places; what differs is which box is in focus.

A set of the program's modules is named by the coarsest blocks that lie wholly inside it, each with every block it is made
of: each module of the set that holds code lies in exactly one of them, and no coarser choice of blocks covers it and nothing
else. Four things that are no block of `F₀` are such a set:

- a package the hierarchy passes through: the root package of a part, whose children are the part's top level, and the only
  child of a package without code of its own, which the hierarchy holds as one block, the package. Naming one names the
  blocks of its code: the root package its children, and its own code (`pkg$`) where it has any; an only child the package
  around it. The focus on the name is the focus on those blocks. It is said where a focus is read (`blocksNamed`), so that a
  page, a link and an agent that write one name get one picture;
- the own module of a package where it holds no code (`pkg$`), which is a block of the outline (An outline as a picture): the
  blocks of the package around it;
- a part, by its id `part:shop` (Outline), or by the name its manifest gives it where no code goes by that name: the blocks of
  its top level;
- a folder or a file, the modules written in it (`story::Starts`), which names the blocks the name of those modules does.

A folder or a file has a place in the flowchart, the view of its blocks (`Starts::flowchart`), looked for from the coarsest
down. A program of several parts has the parts for its coarsest blocks, and the fiber over one is a view (`V.part`):

- a folder that is a part, or holds each of its blocks that runs, but for its test code, stands at that fiber, as closed as
  an overview is;
- a folder, or a file, with some of the code of one part stands at the focus on its blocks in that fiber. The two fibers are
  taken one after the other, the part and then the focus, so the rest is the rest of that part;
- a folder with code of several parts stands at the overview, where each part is a closed box;
- in a program of one part, that part is the program: no part is named, and its fiber is the overview.

A package of types stands in the overview as a closed box, and has no function for a focus to be the star of. So a folder, or
a file, whose blocks run nothing stands at the overview, pointed at the box of its block where that is one, and at the
overview alone where they are several. A folder that defines neither a function nor a type, of constants or without code,
names no block and stands at the overview too; without code it lies in the part whose project is around it. Blocks of test
code alone are read with the test code (`V.tests`), without which `F₀` does not hold them.

Where the reading of a place starts is a question of its own (`Starts::at`): a file starts at its place in the flowchart, and
a folder at its outline, which is asked of the same blocks (An outline as a picture).

A folder is a set of the program's modules, never a program of its own, so the command line reads the project around it
(`page::project_around`): its modules go by the names the program gives them, and the rest it exchanges types with is
there to draw. A folder that cuts a package names the blocks on its side of the cut. A repository of several projects is
read whole by `serve`, and one project of it by the command line, which opens the same view without the part its graph
is all of.

The part read alone draws its fiber in the whole where nothing the picture shows of it is known only through another part:
the same boxes and lines, by the names the part has alone (two parts that hold one name hold it under where each lies,
`parts::apart`, and a type two of them name alike is said with its module, `model::Shared`). A route of another part that
it requests is an address in the world in both: `HTTP(part)` stands between the parts, on the overview that draws them
side by side. What a part alone lacks is seen on both sides of the border of two crates of a workspace. The one that uses
the other's code holds it as a library: a type of the other part stands in the library's box, and in the fiber of the
whole at its home among the program's own. The one whose code is used holds neither the classes the other composes its
types into, whose family they are of in the whole, nor the paths the other hands its functions. And of a library each
reads, a part alone holds what its own code reaches, the whole what any part's does, whether or not one uses another.

A file of a revision, or of a vision, is asked about by its place in the tree: such a reading lies in a directory of its own,
and a file lies in it where it lies in the repository (`changes::Laid`). So a folder holds what it held at either side of a
comparison, a module deleted from it too.

The plan `F_U` is the star of `U` in `F₀`:

- the functions of the packages in `U`, with every place they make, take or touch. A type stands in its
  kind (`kindOf`), the box it has while its family is closed, and `F_U` holds that box whole: a box of
  the focus is the box of the overview, never a part of it. A library is a quotient of the fiber, taken
  after it: its frame holds the types of the library that the focus makes or takes, and a type of the
  library that only the rest uses is no box of the focus, since a fiber that held the whole library
  would draw every tensor of the program beside one module that takes one shape;
- the rest of the code, every other function, each in the coarsest package of `F₀` that holds no code in
  `U`, whatever class or base holds it there, and those packages in one frame, *the rest*. A function of the rest keeps of its lines only those
  to a place of the star and its calls with an end in `U`; what the rest does among itself is no line of
  the focus, and a function of the rest with no such line is not in `F_U`;
- a type's home is `F₀`'s, the smallest package that holds every function of the program that makes or
  takes it, so it is the same in every view: in a package of `U` it stands there, above them it stands
  outside every package. A home computed from the functions of the focus alone would move a type into
  a package of `U` that the overview draws outside it.

A picture opens at its coarsest quotient, and a focus is a picture: its packages, the rest, each library and each home
of the program's own types (The types of one home) are one box until the reader opens them, by the same sets of `V.open` as
the overview's. The fold is taken after the fiber, so the box of a library or a home counts the types of it that the star
holds. A focus on one module is asked for to read its arrow, `takes → module → gives`, so the view the click on a file gives has the folds of that signature open: the libraries of the
types its functions make or take, and the homes around the module, where every type that crosses its border stands. That is a
value of `V.open.libraries` which `story::start` writes, no rule of the plan: a link that names the module alone draws it
folded.

What is open is the map `q_U`: a package of `U` as the reader has it open, the rest one block until
it is opened, and then each package of the rest a closed block, which never opens (a package of the
rest is brought into the focus by naming it, which is another fiber). The picture is `F_U/q_U`, by
the same `imageOf` as every picture, so the border of a closed package of `U` is the border it has in
the overview opened to the same packages: the same type boxes on the same sides. The rest is one block
on both sides, as a place that is read and written is (`from X ⇄`, `into X ⇄`): the page draws it as
`~in` on the left, with what it hands the focus and its calls into it, and as `~out` on the right, with
what it takes and the calls the focus makes into it; opened, each of its packages stands so in a frame
on each side, one block drawn twice. A type crosses the focus one way or both, and is drawn on the side
it crosses: on the left where a function of the focus takes it, on the right where one gives it, and
one the focus takes and gives twice, as a place of the world that is read and written is. So a focus
reads as its arrow, `what it takes → the focus → what it gives`, and a library whose types stand on
both sides is a frame on each. The rest draws of its lines those that meet the focus: it hands the
focus what the focus takes and takes what the focus gives; a line of the rest to a type the focus only
gives, or from one it only takes, is what the rest does among itself. A type no line of the focus
reaches is no box (`restSides`).

The routes of a kind (every command, every test, all that a library exports) are a fiber of the program,
taken before any quotient: the predicate is "a route of the kind reaches this function", along the calls,
what building a class runs, and what a call by name may run instead (`kindCode`). Its fine plan `F_K` is
`F₀` over that code and nothing of its own: each function in the package, the base and the class `F₀` puts
it in, with the lines `F₀` draws of it. A path that a caller outside the kind makes whole stays whole, since
the fiber selects functions and reads no code anew; a function the program calls only from outside the kind
stands in the fiber, and the call does not. A block that is left with one box is passed through, as it is in
`F₀`. So picking a kind is a filter, and every other coordinate keeps its meaning: the packages open as they
do in the overview, a focus is a fiber of `F_K` as it is of `F₀`, and a library is a frame. Fiber and
quotient do not commute (sentence 5), and here the fiber is first: the overview of the kind's code, never
the kind's part of a drawn overview. One route of the kind is read on its own page, where it has an order.

Every view the page draws is a function of one value, the view state `V`, the one the page's address
holds. Its coordinates are of two sorts. What the reader looks at decides the fine plan: a route
(`V.route`), or else the code of the routes of a kind (`V.kind`), one part (`V.part`), the packages in
focus (`V.focus`) and whether the test code is drawn (`V.tests`). What the reader has open decides the map `q`: the
parts, packages, steps and functions opened (`V.open.parts`, `units`, `steps`, `functions`), the
families opened into their members (`families`), the groups of places and the directories on the disk
opened (`places`, `dirs`), and the libraries and the homes of the program's own types opened (`libraries`). What is not
named is closed, in every view, so a view names what is open in one way. So a picture is

    picture(V) = image(F(V), q(V))

and the page computes it with one function, `plan()`. The view is the first of route, focus and
overview that `V` names, and each view is a row of one table (`VIEWS`): the fine plan it builds
(`routeBase`, `focusBase`, `overviewBase`), what it has open, the boxes it never opens, and
what it draws beside the image (the rest of a focus on both sides). `plan()` takes the fine plan,
coarsens it by `coarsen`, the same `imageOf` for every view, merges the siblings and hands the page
the image. No view draws from a construction of its own.

A view reads only some coordinates: a route reads its steps and functions, never the packages; the
overview reads its packages and parts, never the steps. A coordinate a view does not read leaves its
picture as it is, and the picture is a function of `V` alone: drawn again after every other state, it is
the picture it was. The one law of the views walks this space on every small program: each view, with
the test code and without, at the closed picture, at each box of each coordinate opened alone and at
sets of them all drawn from a seed; each picture has both ends of every line among its boxes, refines
the picture with one box fewer open (the oracle), counts the fine lines each line stands for, and draws
each box where its plan puts it. The keys of `V` are read from the page, so a coordinate added to it
and not walked by the law is a fault of the law.

On the image the model merges the siblings (above, `siblings`) and takes the order of the places on the disk
(`meet`, "Paths as terms"), and the page then does only what is a quotient of `F` or a way of drawing it: the storage quotient and the fold (above); a value with no name and no type of the code's
drawn as a wire from its maker to its takers, a vertex between two arrows contracted (a homotopy, as
in rule 6), never one at the route's border, whose taker is beyond the plan ("A route's domain and codomain"); a type no line touches left out, since it lies on no border; and a place the route
finds and changes drawn twice, `from X ⇄` on the left and `into X ⇄` on the right, one place with
the side `both`.

Each law is then a theorem of the construction, or it is not yet, and says which:

| Law | Why it holds | What checks it |
| --- | --- | --- |
| Incidence | `F/q′` maps onto `F/q` along the blocks | the oracle (`checkOpenings`), `pictures.py topology`; `engine/tests/plans.rs`, for every set of open steps: each line counts the fine lines that cross a block's border, by channel |
| Containment, Moment | functions of `F` | the oracle, `topology`; `plans.rs`: each box stands where it stands with every step open, and a closed family opens into a frame with the id of its box for each value it stands for (`valueBox`, the walk's rule) |
| Side | decided on `F/q₀` and carried by `q` | `topology` (a place that changes side) |
| Closing | `q` is a function of the set of open boxes | `topology` (closing draws the picture it was) |
| Reading | the own arrow of an opened step is its border | `topology` |
| Endpoints | every image of a place or an occurrence is a box | `pictures.py walk`; `plans.rs`, for every set of open steps of every route and every set of open packages of every overview: every line of the picture the model hands the page, its siblings merged, has both ends among its boxes, and the members of a merged box draw the same lines, calls among them (`ends` in `plans.mjs`) |
| Across the cut | a cut step's arrow is the image of its body, made by the same construction (`cutArrow`) | `plans.rs` at the budgets 1, 2 and 3 (`ATLAS_FINE_BUDGET`), which cut the small programs as a large one is cut: each line of a cut step counts the fine lines its body draws there, and each cut step of the closed picture, opened and planned anew, refines the picture it was cut in (`cutOpenings` in `plans.mjs`); at the same budgets a route whose body, unfolded, has 2^40 occurrences, which only an arrow made without unfolding the body can plan (`a_step_beyond_the_cut_is_made_without_unfolding_its_body`); `topology` with a small budget |
| The overview | `F₀/q` maps onto `F₀/q′` along the blocks, as a route's pictures do, the calls a channel among them | the oracle; `plans.rs` (`every_package_view_is_the_image_of_its_plan`), for every set of open packages and parts of every program: each line counts the fine lines it stands for and none is reached, a type internal to a closed package draws none, each call goes between the blocks of its ends, and the picture is a function of the set of open boxes; all of it again without the test code, whose plan is the fiber of the plan with it |
| A focus | `F_U` is a fiber of `F₀` closed under kinds, its homes `F₀`'s, and `q_U` a map on it | `plans.rs` (`every_focus_is_the_image_of_a_fiber_of_the_overviews_plan`), for every set of packages in focus and every set of open packages: each closed package has the border it has in the overview opened alike, its libraries and homes folded and open, each type the home `F₀` gives it, naming a package that is no block draws the focus on its blocks (`namingFaults`), the plan is the star of the focus restated on its own (`starOf`), the oracle with `q_U`, the lines count the fine ones, every line has its ends, and closing in turn draws each picture it was; the program `plans/focus-shapes` |
| The routes of a kind | `F_K` is the fiber of `F₀` over the code the kind's routes reach, built by `overviewBase` itself | `plans.rs` (`the_routes_of_a_kind_are_a_fiber_of_the_overview`), for every kind of every program: each frame, function and type of `F_K` is `F₀`'s, a function in the frame it has there or the nearest above it that `F_K` draws, with no line to a type it lacks there; every function a route of the kind runs in its own finest plan and that `F₀` draws, `F_K` draws; and each function of `F_K` is reached from an entry of the kind along the graph's own edges, read without a plan (`kindFaults`); the walk of the view state takes a kind with a focus and with a part |
| A route ends at a place | the codomain of a route closed is what crosses its border: what it gives back, whatever its type, writes, sends or runs; a value at the border is never contracted | `plans.rs` (`every_route_ends_at_a_place`): every route closed whose code gives something as the graph says gives a value, changes a place or makes a call; a route whose code gives nothing ends at 1, a finding of the program the law names (The terminal object); where the plan draws otherwise, a fault marked with #446, #447 or #448 |
| Every view | `picture(V) = image(F(V), q(V))` by one `plan()` | `plans.rs` (`every_view_state_draws_the_image_of_its_plan`), on a walk of the view state of every program: endpoints, the oracle, the counts, each box at its plan's home (a type at its home in `F₀`), a coordinate the view does not read changes nothing, and each picture drawn again is the one it was; the coordinates of `V` read from the page |
| A library's frame | a library is a block of `F₀`'s types, its home the block's, and closing it is a coarser `q` | the walk of the view state (`libraryFaults`): in the overview and a focus each box of a type of an open library stands in its frame, which holds no other and stands at the library's home; closed, the library is one box that counts its types; closing an open frame draws the image of the open picture (`refines`) and moves no other box; a route draws no library; the programs `plans/library-frame` and `plans/library-frame-rust` |

The oracle holds the pictures to one another, not to the program. Whether `F` says what the code
does is a test of its own, `engine/tests/plans.rs`: beside a small program a `.plan` file writes down
the plan its code implies, derived from the code and this page, never from what Atlas draws, and every
fact of it must hold of the plan Atlas builds, and no other. What Atlas gets wrong today is marked
with the issue that tracks it, and the mark goes with the fix (`engine/tests/plans/README.md`). The
test runs the viewer's own model in node, the function every picture is drawn from, on every route of
the pairs and of its programs.
**Where.** `plan`, `sitesOf`, `figureOf`, `FIGURE_FIELDS`, `FIGURE_SLOTS` and `figurePart`, `setsAt` and `resolveWhole`, `throughOf` and `partIn`,
`changedThrough` and `changesOwner`,
`coarsen`, `siblings`, `cutArrow` and `typesOf`, `handTo` and `checkOpenings`, the view state `V`, `VIEWS`, `viewOf`,
`routeBase`, `overviewBase` and `overviewOpen`, the focus's `blocksNamed`, `focusBase`, `focusOpen` and `restSides`, the kind's `kindCode`,
and `routeContext` in `viewer/plan.js`,
`cutOpenings`, `ends`, `overviewFaults`, the focus's `starOf`, `borderOf`, `focusFaults` and `namingFaults`, the kind's `kindFaults`,
the walk of the view state, `viewFaults`, `stateFaults`, `generated` and `coordinateFaults`, and where a route ends,
`endsFaults`, in `engine/tests/plans.mjs`;
the field an argument reads, `Steps::fills` and `Steps::read_of` (`body.rs`); the class each field of a class holds, `Node::holds`;
which parameters of no type of the code's hold a value, `builder::settle_parameters`; the fields a condition tests,
`Steps::tests` (`body.rs`), and whether a figure is made sure of, `guarded` in `viewer/plan.js`; the names a body binds
by its own code, `Steps::binds` and `Steps::literals` (`body.rs`), and those a function declares, `declaredIn` and
`bodyMade` in `viewer/plan.js`; the names a name computed of names stands for, `body::computed_of` and
`body::stands_for` with each language's `UseSyntax::computes`, and where the body's own code reads them, `Steps::reading`
and `Steps::stood` with each reader's `stands`, and the names a step changes in place, which stand for nothing,
`knowledge::MUTATORS` with Rust's `Body::is_changed_in_place`, Python's `changed_bindings` (`Seen::changed`) and
TypeScript's `Body::changed_in_place`; the values of one kind from beyond that keep their names,
`split` and `splitBy` in `viewer/plan.js`; `tools/pictures.py`; `engine/tests/plans.rs`; the recursion, literals and
locals pairs (`common::a_recursive_call_takes_what_its_call_hands_it`, `common::a_list_made_by_a_literal_is_made_by_the_body`,
`common::a_local_is_bound_by_the_bodys_own_code`, `common::a_name_computed_of_names_stands_for_them`,
`common::a_name_changed_in_place_holds_a_value_of_its_own`, `common::a_name_a_function_changes_holds_a_value_of_its_own`).

### Saturation: when the order of a view does not matter
**What.** A set is saturated by an equivalence when it never cuts a class in two.
**In Atlas.** A filter and a quotient commute exactly when the filter's predicate is saturated by
the quotient's equivalence. Otherwise the order of a view is meaning, and Atlas takes the filter
first, so the reader decides what exists before the quotient decides how it groups. Test code is
such a predicate: a package holds tests beside the code they test, so the overview without the test
code is the quotient of the fiber, and a package that holds both is a box both overviews draw with
other lines (A filter: the program without its test code). A type picked
in the Type lattice is the set of its values, the type and every type below it (a class below its base, a type
below the family `kind` puts it in, a shape below its rank family: the lattice draws both orders as one), and the Flowchart
lights its fiber in a route: a box is lit by what it is, so a closed family the pick cuts in two
opens, and a box lit whole opens into lit kinds. What a box holds inside (a family its parts, a step
the values its inner steps make and take) is lit dashed and does not open: a step claims no type.
**Where.** `design.md` §1, "When order matters"; `engine/tests/laws.rs` holds both orders to each
other on graphs `proptest` draws, and shows a filter that cuts a class in two. The pick:
`valuesOf`, `typesIn`, `lightOf` and `cutBy` in `viewer/plan.js`, held on every route of the pairs
and plans by `engine/tests/plans.rs` (#296, #306), with the law that the pick of what a box is lights it whole.

## Type theory

### Types are objects
**What.** A type is a set of values with the operations on them.
**In Atlas.** Each type is an object, Memory(type), and every place carries a *what*: the type,
the path, the table, the command. A module, a class and a function are code, not values: what a
library's module holds as data is the place (`Global(os.environ)`, not `Global(os)`).
**Where.** `design.md` §0; `model.rs`, `World`.

### Containers and type parameters
**What.** A container is a functor on types: `list[T]` holds values of T. A class with type
parameters is one type, whatever its parameters.
**In Atlas.** A generic's arguments are values only where the generic holds or stands for them
(`Vec<Month>`, `Option<T>`, `Promise<Regel[]>`). `DrawingArea<DB, Shift>` and `ndarray[..]` are
each one type, in every language. A type a trait leaves to its implementations (`Self::Item`) is the one each
implementation fixes (`type Item = Book`): in the implementation that type, in the trait any of them. A tuple is the
values it pairs where it stands for one value (`-> (Config, Store)`); a collection of them holds pairs, of a type the
code does not name (`Vec<(NaiveDate, f64)>` holds no `NaiveDate`). A tuple of any length (`tuple[Station, ...]`) is a
collection itself. A map holds its values by its keys, a family of lenses indexed by the key (Lenses): `dict[Mode, Plan]`,
`HashMap<Mode, Plan>` and `Record<Mode, Plan>` are one value that holds Plans, the key choosing the Plan a lookup gives
as an index chooses an element of a list, no value the map holds. What a parameter, a local or a value its module keeps
holds is what its type holds as its language reads it, never a name its type merely writes: the module's `PLANS: Record<Mode,
Plan>` is a value of Plans from beyond, as `PLANS: dict[Mode, Plan]` is, and `const out: Where[] = []` holds Wheres. So is
what a function gives back: one that returns `Vec<(String, Vec<Where>)>` gives back pairs, and none of the Wheres its steps
make. A value declared as the language's container is one, a field as a name (`n.touches: Touch[]` is an array), so a method
called on it is the language's operation. So is a part a subscript or a lookup picks of a collection, of the type of what
the collection holds as written: `rows[0]` and `rows.at(0)!` of `rows: Level[][]` are arrays, `&mut rows[0]` and
`rows.first_mut()?` of `rows: &mut [Vec<Level>]` vectors, through what holds one value and is read as it (the guard
`ROWS.lock()` of a `Mutex<Vec<Vec<Level>>>`). Where the code writes no type, a literal says what each element is
(`[[first]]` holds arrays), and Rust says which places a method may change: a name bound `mut`, a part picked of one,
and a name bound to a `&mut` borrow of such a part.
**Where.** `knowledge.rs`: `python_container`, `TYPESCRIPT_CONTAINERS`, `RUST_CONTAINERS`, the maps `PYTHON_MAPS`,
`TYPESCRIPT_MAPS`, `RUST_MAPS`; `body::element_written`, with each reader's `written_as` (`rust/body.rs`,
`typescript/body.rs`), and the readers' `Body::picked`, `mutable_place` (Rust) and `picked_literal` (TypeScript);
`Param::holds`, read by `writesType` in `viewer/plan.js` and by the principles, and
`Returns::holds`, read by `flow::made_from`; the Rust reader's
signatures (`rust/passes.rs`, `fixed_by_implementations`; `rust/module.rs`, `type_names`, with `RUST_COLLECTIONS`); `typescript/module.rs`, `type_names`, with `TYPESCRIPT_COLLECTIONS`, and `typescript/body.rs`, `typed` and `world`; `python/module.rs`, `type_names`, and `pytypes::outer_classes`, with `python_collection`.

### Narrowing
**What.** A test of a value's type refines its type in the code that runs only where the test
holds: there the value lies in the fiber of the test over `true` (flow-sensitive typing).
**In Atlas.** A guard of the language's own (`Array.isArray(x)`) narrows `x` to the language's
container where it holds: on the right of `guard && ..` and of `!guard || ..`, in the arm of an
`if` or a `?:` the guard decides so, and after an `if (!guard)` whose arm leaves. A method on the
narrowed value is the language's own operation. A function written inside is a scope the guard does
not reach. Python's narrowing is ty's.
**Where.** `knowledge::TYPESCRIPT_GUARDS`; `Body::narrowed` (`typescript/body.rs`).

### Wrappers are identities
**What.** An identity arrow `1_A: A → A` hands on its value unchanged; composing with it changes
nothing.
**In Atlas.** An expression that hands on the value inside it is an identity on what Atlas reads of
the value: parentheses, a cast or an assertion (`as`, `satisfies`, `!`), a reference (`&x`) and a
dereference (`*x`), and an unwrapping (`await`, `x?`, `x.await`), since a promise, a coroutine, an `Option` and a `Result` are read as what
they hold. A value read through any of them is the value inside, so a change, a place or a call
written through a wrapper is the one written without it. Moving a value into a container that holds
one and is read as it (`RefCell::new(x)`, `Box::new(x)`, `Rc::new(x)`) hands on that value: no new
one, as a copy makes (`copy.copy(x)`), so it is no step. A cast also names a type, and where the
question is the class a method runs on (`(x as Store).f()`), that type answers it.
**Where.** `tree.rs`: `Wrappers`, `wraps`, `beneath`, `outermost`; each reader's `WRAPPERS`.

### A decorator is part of the definition
**What.** `f′ = d(f)`: a function made from another by a function on functions. Where `d` gives back a
function of the same domain, `f′` is `f` run inside a wrapper, and the codomain of `f′` is that of `f`
plus what the wrapper may end with.
**In Atlas.** A definition is no step of the body it stands in, and what a function is defined under is
part of its definition: written as a name (`@checked`) or as a call that gives it (`@strict(least=1)`), in a
module or in a class, the forms say the same and none is a step. The functions a definition stands under
are its guards (`Node::guards`), a mark on its arrow (`guarded`), each resolved to the function it names where
the graph holds it; the types a caller sees are the type checker's, which applies the decorator. A call of
the function ends with what its guards end with. A body's nested functions are read as part of it, so a
guard's errors are those of the decorator's own body and of the wrapper it gives back together. A library's
decorator is reached with the function under it. Wrapping a function by hand after it is defined
(`tidy = guarded(_tidy)`) is a step, and the name holds a value whose function the code does not say. A decorator
that gives its function back unchanged and only marks it (`vectormesh.design.option(axis)`) is an identity on the
arrow; where a library's table says its mark names the choice the function runs under
(`knowledge::PYTHON_CHOICE_NAMES`), the name it is handed is that choice's name (`Node::names_choice`). The decorator
is known by the import path it is named through, with or without stubs, and the table names the argument by its place
and by its keyword, so `option("skip")` and `option(axis="skip")` name the same. The name stands on a choice of the
stage's own class's route, one whose arm runs the stage on the instance (`self.skip(x)`), and on no other choice that
holds a call of it (`if verbose: model.skip(x)`).
**Where.** `python/passes.rs` (`link`), `python/body.rs` (`holds`), `pytypes.rs`; `builder::settle_fails`;
`view.rs` (`reach`). The pair `engine/tests/pairs/guards`, held by `pairs_python.rs`. The choice an option names:
`choiceNode` in `viewer/plan.js`; the pair `pairs/designs`, held by `pairs_python.rs`
(`an_option_names_the_choice_a_bare_condition_leaves_unnamed`) and `plans.rs`
(`a_design_draws_its_configuration_its_options_and_its_shapes`).

### Behavioural subtyping
**What.** A subtype can stand wherever its base stands (Liskov).
**In Atlas.** An override keeps the promise of its base: it takes at least what the base takes
(parameters contravariant) and gives what the base gives (results covariant), and it is held to
each base along the class's method resolution order, the C3 linearization of its bases in their
declared order. A subclass of a generic base stands where the base stands as the subclass fills
it in: `Boekwinkel(Winkel[Boek])` keeps the promise of `Winkel[Boek]`, the base's `R` replaced by
`Boek` wherever the promise names it. Where a language types structurally (TypeScript), a type
stands where another does when it has every member the other declares.
**Where.** Principle `overrides`; `model::linearization`; for Python ty decides it (`pytypes.rs`).

### Shapes and their rank
**What.** A shaped array type `D[A, s]` (dtype `D`, array type `A`) has a shape `s`, a word over axes: a named axis
(`batch`), a variable bound once per checked call; an anonymous one (`_`), free per array; a fixed size (`3`); a size
an expression gives (`{self.hidden_size}`); and at most one run of axes (`...`, `*name`). A shape stands for the set of
concrete shapes it admits, and `s ≤ t` when every array of `s` is one of `t`: a preorder by containment. The rank
`r(s)` is the number of single axes, exact, or "at least" where a run stands. It is a map from shapes to ranks; its
fibers, over one `D` and `A`, are the rank families, and the most general shape of each fiber, every axis anonymous
after a run where the rank is open (`_ _`, `... _`), is an upper bound of it: every shape of the fiber is `≤` it.
**In Atlas.** Each shape the code writes is a type of its own, named by its shape: two names are two variables, so
`batch dim` and `batch ndim` are two types, and so are `Float[..]` and `Int[..]`. A shape stands in its rank family
as a subclass stands in its base (Coequalizer: a quotient), however few shapes of that rank the program or the route
holds: the rank is a map on each shape alone, and a fiber of one is a fiber, so a shape's closed box is the same in
the overview and zoomed into a route, whatever other code holds (#425). Closed, `Float Tensor · 2D` stands for the
rank-2 float tensors the picture holds (`· ≥1D` where the rank is open, `· any rank` where no axis is promised);
opened, it is a frame around the shapes themselves, the finer level, where the names of the axes show, each shape as
its axes in the names its signature gives them (`batch × dim` of `batch {self.dim}`), the frame saying the dtype and
the rank. A picture opens with every family closed; one control opens every rank family of the picture and closes them
again (`shapesOpen`), both states quotients of the same plan, shown where opening tells something: two families, or one
holding more than one shape (`shapesFold`). The family is named by its dtype, array type and rank, never in
the annotation's own notation: `Float[Tensor, _ _]` would read as a type the code wrote, and a box that says what the
code does not is a guess. A shape the code writes as `_ _` is a member of its family like any other. A run alone
(`...`) promises no axis, and its notation says nothing a reader needs: it is named as what it says,
`Float Tensor · any rank`, whether or not a family holds it; alone in its family it stands as itself, since opening it
would only repeat its name. The family is a
quotient of the picture, never a fact of the graph:
the shapes, the steps and their lines are the same with it closed or open. The preorder is what an override keeps
(Behavioural subtyping); a family is never ordered above another in the picture, since the ranks are no base the
code names. Names are not unified across axes, so `batch batch` is read as `batch _`. A shape is the type of the value
on a wire as well as of a signature, though the type checker reads it as its array type alone (jaxtyping tells it
`Float[Tensor, "batch dim"]` is a `Tensor`): a name holds the shape its parameter or its annotated assignment declares,
and a call of the code's own function gives the shape that function returns, or, unpacked, the part of the tuple it
returns. The declared shape refines the checker's type and stands for it only where that type is its array type.
Where a body's codomain is decided (what an opened step's own arrow gives back: One fine plan, every picture its image),
the value the body returns as a call gives it is compared as its language reads its type: two shapes of one library's
array type are one type there, whatever their dtype and ranks, so a body that returns a call's
`Float[Tensor, "*lead {self.out}"]` under a written `Float[Tensor, "batch 16"]`, or the other way round, gives back what
the call made. Every other value the body's steps make is compared by its shape. Whether the written dtype or shape
claims more than the call proves, or contradicts it, is a question of the shapes, not of what the body gives back.
**Where.** `shapes.rs` (`Array`, `Axis`, `Rank`, `family_id`, `name`, `one_array`), `families.rs` (the rank as a kind),
principle `overrides` (`Array::fits`); on wires `python/body.rs` (`Seen::declared_shape`) and `python/passes.rs`
(`shaped_returns`); what a body gives back `flow.rs` (`made_from`); the pairs `shapes/python` and `modules/python`;
the control, `ranksIn`, `axesOf`, `shapesOpen` and `shapesFold` in `viewer/plan.js`, held on the pair `designs/python`
by `plans.rs` (`a_design_draws_its_configuration_its_options_and_its_shapes`).

### A library's types stand in their library
**What.** The types a program holds are ordered by a lattice of quotients, each coarser than the one below it: library ›
array type › dtype › rank family › shape. A shape is a type; its rank family the quotient by the rank (Shapes and their
rank); its dtype and array type the quotients that forget the rank, then the dtype; its library the quotient that keeps
only what makes the values. Each level is a partition of the types, and zooming moves along the chain one level at a time.
**In Atlas.** A type is of the library whose values it is: a type past the code or a library's class of the top package
its module is in (`torch` for `torch.nn.Module`), a shaped array of its array type's (`Float[Tensor, "batch dim"]` with
`Tensor` imported from torch is torch's, though jaxtyping writes its shape), and a type of the library its kind is of, the
box it stands in while its family is closed. Forms that say the same are one construct: `Float[Tensor, "batch dim"]`,
Rust's `ndarray::Array2<f32>` and `ArrayView<_, Ix3>`, burn's `Tensor<B, 3>` and a TypeScript shape type each name a
library, a dtype and a rank, whether or not a runtime enforces them, and each reader supplies only how its language spells
them. The overview and a focus draw the library: one of two types or more of the plan is a frame around the boxes of its
types; closed, it is one box that says how many types of the plan it stands for, `torch · 6 types`, as a folded directory
says its files. Both open at their coarsest, each library closed until the reader opens it (`V.open.libraries`). A library
of one type is that type, since a frame would only name it again. The overview stands one fold above the finest level the code writes: a shape stands in its rank
family until the family is opened, and the family in its library's frame. A level the code does not write is no step of
its own: a bare `torch.Tensor` stands as `Tensor` in the frame, and the dtype and array type stand in the label of a rank
family's box (`Float Tensor · 2D`). A library closed is one box, so its types share one home, as a family's do: the
smallest package that holds every function that makes or takes a type of it, and the frame stands there. A focus counts
the types of its own fiber (One fine plan, every picture its image), and draws a library whose types it takes and gives
as a frame on each side. A route draws its values at their moments and draws no library.
**Where.** `families::library_of` (`flow.types.library`), `Node::array` (`python/passes.rs`, `array_types`); `libraryOf`,
`LIBRARIES`, `libClosed`, `libFrameOf`, `libraryFrames` and `placeOfType` in `viewer/plan.js`, the overview's home by
block in `overviewBase`, the focus's star in `focusBase`; held by `libraryFaults` in `engine/tests/plans.mjs`, on the
programs `plans/library-frame` (Python, jaxtyping) and `plans/library-frame-rust` (ndarray).

### Method resolution order
**What.** A linear extension of the order of inheritance: one sequence of a class and its
ancestors in which every class comes before its bases and each class's bases keep the order it
declares them in (the C3 linearization).
**In Atlas.** The method a value of a class runs for a name is the first definition along its
class's order, and building it runs the first initializer along it: what building it takes, and
what a call of the class hands its arguments to (`super(..)` in a constructor hands them to the
one its base runs). The picture's step, the paths a call completes and the rules' comparison read
the same order: in a diamond `D(B, C)` over `A`, a `D` runs the `f` of `C` before the `f` of `A`
that `B` inherits, and `D(..)` runs the initializer of `C` where `D` and `B` have none. A call
through a class (`C.f(x)`, `C.prototype.f.call(x)`) runs the `f` along `C`'s order, on the value it
is handed first, and no override of it. A `super()` call written in `K` runs the next `f` after `K`
along the order of the value's class, not of `K`: in `D(B, C)`, a `super().f()` in `B` runs `C.f` on
a `D`. Where the value's class is not known, it may be `K` or any class below, and the call runs
the next `f` after `K` along each of their orders: one of them, on that class. A call by name on a value
whose class is not known may run, for each class the value may be (the class of the method it reaches or
one below it), the `f` that class runs along its order, on the values that run it: in `D(B, C)`, a call
of `C.f` may run `B.f` on a `D`, though `B` is not below `C`, and there its `super().f()` runs `C.f`. The
alternative is that method on that class, a body as any step on a known class runs it, named by the
class it runs on (`D.f`); one of a class below the method's own runs on any value of its class, whose
class is not known. A call through a class, and a `super()` call on a value whose class is known, run
the one their call names. The name `D.f` is the author's name for the `f` a `D` runs first along its order, so it
names a step only where that is what runs: an alternative of a `super()` call runs the next `f` after `K`, which
`D.f` does not name (on a `D(B, C)`, `D.f` is `B.f` where `super().f()` in `B` runs `C.f`), and is named by the
class that defines it, as the same call on a value whose class is known is (`C.f`). A value built at the call (`Block().show()`, `new Block().show()`, a unit struct's
name `Plain.show()`) is of that class alone; a declared one (a parameter, an annotation, a return type, a field)
may be that class or any below it. A Rust trait is below its supertraits (`trait Block: Named`), so a value of it
runs their methods along its order. A call through a trait (`Language::parse(&words, text)`) names no class: the
type it runs on is the value's it is handed first, as in `words.parse(text)`, which is the same call written another
way. Calling an instance (`head(x)`) runs a method of its class on it, and is that method called on it
(`head.__call__(x)`), the same call written another way: the value called is the value it runs on. Which method is
the first `__call__` along the order, unless a library's class says otherwise: torch's `Module` runs `forward`, so a
call of a module runs the first `forward` along its class's order that comes before `Module` (`head(x)` is
`head.forward(x)`), and a class before `Module` that defines `__call__` itself is called through that. The library's
word is a table (`knowledge::PYTHON_CALL_RUNS`), never a rule for every `__call__`: a class no such library class is
above is called through its `__call__`, whatever else it names `forward`.
A `super().__call__(..)` written in `K` (`return super().__call__(*args, **kwargs)` in a base below `Module`, or in a
cooperative mixin) is the name looked up along the order of the receiver's class after `K`, as every `super()` call is:
on a value of class `D`, the first class after `K` along `D`'s order that defines `__call__` runs it, and a library's
class that says what its call runs (torch's `Module`, `Node::runs_by_name`) runs the method `D` runs for that name,
`D.forward`. So in `Diamond(Base, Stopper)` the base's call runs `Stopper.__call__`, which hands nothing on, and no
`forward` runs; in `Mixed(Mixin, nn.Module)` the mixin's call runs `Mixed.forward`; and in `Crossed(Callable1, Module0)`,
whose order puts the module before `Callable0`, `Callable1`'s call runs `Crossed.forward`, though along `Callable1`'s own
order the call after it is `Callable0`'s. It is asked for `__call__` alone, the name through which an instance is called,
which is what the tables speak of. On a value that may be `K` or any class below, it runs, for each, what that class's
order gives, one alternative per class. A `__call__` it finds is named by the class that defines it, as any method a
`super()` call runs (`Diamond.__call__` opens into `Stopper.__call__`); the method the receiver's class runs for the name is
the receiver's, as any method run on a class below the one that defines it (`Layered.__call__` opens into
`Layered.forward`, where `Layered` inherits the `forward` of `Shallow`). It
hands on what the call was handed (`*args` and `**kwargs` gather the call's arguments), and where its own signature says
nothing of what it gives (`-> Any`), it gives what the functions it may run give. The library's method is no step of its
own: the library says only which name runs. A class is a route by the method its call runs, found the same way: its
first `__call__` along its order, followed through what each runs on an instance of the class. The order goes on through a class the
reading does not reach: ty knows the bases of a library's class whose module Atlas has not read, and where such a class
lies on the way from a class that is read to one that is (`Dense(Shaped)`, `Shaped(Component)`), it stands in the order
as an outside class with the bases ty gives it, so that the builder, the passes that settle parameters, the library's
fiber and the route walk one order. That a method is absent from the graph is no fact about its class: a class is in the
graph as far as it was read and as far as the library's fiber kept it. So what a call by name runs is asked of the graph
as read, before the library is cut to its fiber, for every such call of the program and of the library and every class
its receiver may be, and the fiber keeps what the walk read to answer it: the functions it names (a library's `__call__`
the walk stops at among them) and every class along the receiver's order up to where the walk stops, with their bases
(`Ranked` of `Mid(Ranked)`, a class of a module read of which nothing of its own runs). With those kept, the graph as drawn
gives the answer the whole graph gave. A class stops the walk where its body defines the name, whether as a method or by
binding the name another way (`__call__ = silent` in `Assigned`, `Node::defines`): the graph holds no method of it, the
call is not resolved and stays drawn as written. A walk that passes a class beyond what was read before it finds a definer
passes it only where ty read that class's body and it defines no `__call__`; past a class nothing read says the members of
(`Veiled(Mixin, Unseen, nn.Module)`, `Unseen` from a library not installed), the call is not resolved and stays drawn as
written, and no `forward` is drawn on the strength of what was not read.
**Where.** `model::linearization`, `model::initializer_along`; `principles.rs` (`Index::mro`),
`builder.rs` (`family`, `method_of`, `initializer_of`), `flow.rs` (`method_on`, `method_after`,
`built_from`, `Step::named`, `Ix::step_of`, `Ix::runs_below`, `Runs`: what a call runs, asked by the route and by the passes that settle parameters and errors);
the method a called instance runs in `pytypes.rs` (`Reader::runs_on_call`, `By::Runs`) and its receiver in `body.rs`
(`Step::called`); the pair `modules/python`; a call by a method's name on the receiver in `python/body.rs`
(`Body::by_name_on_receiver`, from `builder::defined_after`), on the site as `Site::runs` with `Site::after`, run by
`flow.rs` (`Ix::step_by_name`, `Ix::by_name_after`, `Ix::gives`), asked of the same `Runs` by the routes a class is
(`python/passes.rs`, `mark_called_classes`) and by the library's fiber (`view.rs`, `Library::reach`, on the graph as read,
`parts::graph_as_read`); the bases ty knows of a class not read and whether its body defines `__call__` in `pytypes.rs`
(`Said::lineage`), made edges and `Node::defines` in `python/passes.rs` (`lineage`, and `defines` for a class read); the classes a walk reads in `flow.rs` (`Ix::by_name_walk`, `Runs::read_on`); the
pair `composed/python` (`heads.based`, `heads.library`; #492);
Rust's supertraits in `rust/passes.rs` (`collect_impls`), its unit structs and calls through a trait in `rust/body.rs`
(`Body::unit_struct`, `Body::on_first`).

### Signatures say the arrow
**What.** A function's type is its domain and its codomain.
**In Atlas.** A package names its doors, and each door says what goes in and what comes out. The
unchecked type (`Any`, `any`) says no more than no type; a door's overloads are the signatures its
callers are checked against. A change to an input, of whatever type, is part of the codomain
(`T → T`) and shows in the signature. A function
whose value is used says what it gives back. A call that changes the value it is called on is
such an arrow inside a body, `T × A → T`: a step that makes its receiver anew from what it is
handed (`rows.append(row)`), so a value gathered into a container is followed to where the
container goes. The value it makes anew is the one it was handed, under the same name and of the
same type, one value at the step's moment; a result of no type of the code's it gives besides goes
back to its caller as any such result does. Taking one out is a step too: a loop takes what it goes over and gives each
element under the name it binds (`for n in g.nodes` is `Graph → Node`), so the element is a value
the body makes, not one from beyond.
**Where.** Principles `doors`, `changes` and `gives`; the steps of a body (`body.rs`), with the
calls that change their receiver in `knowledge::MUTATORS`; a loop's step in each reader (`each`).

## Graph theory

### Reach
**What.** The transitive closure of a relation: everything a path leads to.
**In Atlas.** What a step reaches is the closure of its calls; it is drawn apart from the step's
own arrow.
**Where.** `flow.rs`; sentence 6; `Graph::reach`, `view::reach_from`, held to a closure computed apart in
`engine/tests/arrows.rs`.

### An import names a file
**What.** A name means something only where it stands: resolving is a partial function of two arguments, `named : File × Name ⇀
File`, the file that imports and the name it imports. It comes down to a function of the name alone only where no two files
mean another thing by one name.
**In Atlas.** Two folders that each hold an `exercises` hold two things by that name, so no one list of places, the same for
every file, answers both. One rule holds for every reader: what stands nearest the importing file is asked first. Each
language says what near is.

*Python.* A name is asked of a path, a list of folders of which the first that has a package or a module of the name holds all of
it; folders of that name without an `__init__.py` make one package together. The code does not say with which path a file is
run, but it says a good deal of it.

1. A relative import (`from .harness import harness`) is settled by the folder the file stands in, and by no path.
2. A name that a library in the environment has is asked of the project's search path: what the configuration adds, then the
   project's own roots. After those it is the library's. The configuration writes one list for every file, so its order says
   nothing of the file that imports: those of its folders above the file go first, from the nearest up, and then the others as
   they are written. So a `calendar.py` beside a script is taken where the project puts their folder on the path. Elsewhere it
   hangs on how the script is run, and a file that hides a library is the exception. What the interpreter holds before any
   script runs (`sys`, `types`) is named by no file.
3. Any other name is asked of the paths the file may be run with, one after another, and the first that holds the whole name
   answers (a `shop` without a `cart` does not answer `shop.cart`):
   - the file's *home*, with the folders that are on every path: the project's own roots that are not above the file (`src` for a
     file in `examples`) and the folders of the project its environment names (an editable install, a member of a workspace);
   - those folders without the home, as a test runner has them that loads a file by its path: `tests/shop/test_cart.py` imports
     the `shop.cart` of `src`;
   - each folder above the file by itself, the nearest first, up to and with the project's root: each is on the path where a
     script in it runs (`one` for `one/lib/core.py`, which `one/run.py` imports). The files of a folder with an `__init__.py` are
     written to be asked for by the package's name, so such a folder is asked only where it is on the search path;
   - what the configuration adds.
4. A name is the project's by itself only where the search path holds it, a folder the environment names, or one the code puts
   on the path (5). That the environment has no library of the name says nothing, since a program may use one that is not
   installed. So what the home or a folder above the file holds is the project's where ty finds the definition of what the
   importer takes there: `from utils import load` is where `utils.py` defines a `load`, and `requests.get(..)` is not where
   `clients/requests.py` defines no `get` (an import there defines nothing). Until then the import keeps the name it is written
   with, and a module that has a library's name changes nothing of what the files beside it say of the library.
5. A folder the code puts on `sys.path` is one place more, and an addition adds: the place is asked last, and only by a first
   name (the `shop` of `shop.cart`) by which the file finds nothing without it, in the project or in a library. So a program
   with such a line has every name it has without one, and from the same file, whatever else the program does. No order is
   followed: not which line runs first, nor whether a branch is taken, nor what the program has loaded before. Those only say
   which of two files has a name, and an added place has a name only where no other place does.
   - *Which files have the place.* `sys.path` is one list for the whole program, and a program is a file with all it leads to.
     So a folder a file adds is a place for each file that leads to that file, and for all that those lead to. A file leads to
     the files its imports name, `context.py` in `from .context import shop` as any other. It leads to what runs before it as
     well: the `__init__.py` of each package it stands in, and for a test the `conftest.py` of its folder and of those above.
     The folder a program starts in is no such place: any file may be started, so it says nothing of the files that are loaded
     from elsewhere. A place brings uses, uses bring files into the program, and those may add places. Each step only adds, so
     there is a least set that is closed under them, the same in whatever order one goes (Who makes a path whole: a monotone
     formula). In that set a name that several places hold leads to each of their files.
   - *A file that has what is taken.* A place answers for a first name where none of the file's imports by it fails there for
     certain, and something the file takes is there; else another is meant, a library that may not be installed. An import fails
     where its module is there, is code and no package, and has not the name, also where a `try` stands ready for that: Python
     stops at `from transformers import GPT2Model` where the folder has a `transformers.py` without one. A module that is not
     there tells nothing, since it may be compiled or made (`shop._version`), and neither does a name that a package has not. What
     the file uses of a module it imports whole, `b` of `shop.b`, is taken from it as an import takes it, and tells only where it
     is there: where it is not, `shop` may mean something else where it stands. So a folder `transformers` of which the file uses
     nothing but what the folder has not does not answer. What every module has (`__file__`, `__name__`) tells nothing of which it
     is. A module has a name where its code defines, assigns or imports it at its own level, or a function of it says it is
     `global`, and it may have any with a star import, a `__getattr__` or `globals()`. A module that itself imports the name it
     would answer to (`numpy.py` with `import numpy`) is not what is meant, by another file or by itself; the modules of a package
     may ask for the package. What this gives up is a library of which the file uses a name that a module of the project with the
     library's name has too.
   - *Two files, no answer.* A program has one package by a name, so all that a file asks for by one first name is asked of one
     place. Where more than one of the places holds a file by those names, the code does not say which without its order. They
     stay open: no answer is better than the wrong file. So a second line can leave open what the first brings.
   - *The folder* is a path the code builds, read as every path is (`python/paths.rs`). A value that may be several folders gives
     them all, and each is a place: so may a name that the branches of an `if` bind, or the body of a `try` and its `except`. A
     relative one is counted from the file's own folder and from the project's root, whichever has it. The folder above a path is
     the one Python has, by how the path is written: of `.` and of `..` it is `.`, and only `cwd`, `resolve`, `abspath` and the
     like make a path whole, where `absolute` leaves its `..` in. One built of what the code does not say (an environment
     variable, an argument, a name that is bound again) is no place, nor is one outside the project, nor any of a value that may
     be more than Atlas keeps of one. Every way to write that a folder goes on the list says one thing
     (`knowledge::PYTHON_PATH_ADDS`).

   With `insert(0, d)` Python asks `d` before the file's own folder. Where both hold the name, Atlas has the file's own: which
   one a run finds hangs on the order in which the program runs.

A file's home is the folder its own name is counted from: the nearest above it that is no *package*, `one` for
`one/exercises/study.py`. Whether a folder is a package is a fact about the folder, the same for every file in it, and the
project says it in three ways: the folder holds an `__init__.py`; a file in it imports relatively past it (`from .cart import
total` in `shop/`); or a file of the project names a module of it through its name (`import shop.cart`), where that name is no
library's. No line on `sys.path` changes it. No file imports a notebook, so its home is its own folder. A file in a package may
be run by its path too (`python shop/cart.py`), which puts its own folder on the path; then it is in no package for Python
either, which refuses its relative imports, so the home is the side on which the code agrees with itself.

One statement names one package: what `from shop import cart` takes is asked of the `shop` that was found, and `import
shop.cart` binds the `shop` that holds the `cart`.

*TypeScript.* A relative import is settled by the file's own folder; an alias (`@/utils`) by the nearest configuration above
the file. A configuration has the aliases it writes, else those of the ones it `extends`, the last before the first, each
counted from the file that writes it. It has nothing of a configuration it does not extend, one in a folder above it included.
*Rust.* A path starts at the file's own crate (`crate::`), at the module it stands in (`self`, `super`), or at a crate the
file's own manifest depends on. A module of one name in two crates is two modules.

The law: where no import of a folder names a file of another and none the other way, reading the two together is the
disjoint union of reading each alone, node for node and edge for edge. A fiber of the program over a folder that nothing
crosses is that folder's own program. What crosses is then what the code names in another folder: a name the search path
alone finds there.

The types follow the names, since a value goes to the class its type names. ty takes one search path for the files it reads
together, asks it first, then the libraries, and last the folders above the importing file, the nearest first. So most files
are read with the project's path without the places on it that would answer an import with another file than the rule names.
The project's root is a place like the others: it stands above every file, so ty finds it last where the path leaves it out. (ty
looks above a file only below a place of the path, so the folder above the root then stands on it, as one that holds nothing.)
Hence a second law: folders that name nothing of one another are read with one search path, however many there are and
whatever each and the root are called. Two things fall outside it, since each folder then needs a path of its own: a
configured folder with a module that has a library's name, which only the path puts before the library; and a folder with an
`__init__.py` that some of its files count names from and others do not, since ty does so for all of them or for none. That
is a package whose files import one another relatively, and that is on the search path for the names it holds, or has a name
no import can write and is off it.

A file of which an import, or an import of something it imports, is not answered so is read with a path that puts first the
folders those names are counted from, and files that need the same folders share it; where such a path still answers a name
with another file, with one that puts its home first and no other folder. An answer is the file the rule names or none. Of an
import ty finds nothing for, a name the search path holds is the project's still, so what the file calls by it is known,
though not what it gives. And a file for which every path answers some name with another file is read without its types.

The places a file has because of the code (5) stand after all others on the path ty reads it with, the libraries among them,
as the folders do that its environment names. Only what ty finds above the file, off the path, it asks for later still: a
file that has a name from there which a place holds too is read with the folders above it before its places. Files share a
path with the places of them all where none of those answers a name for another file, and otherwise a file has one with its
own. For ty each path is a program by itself, which infers again what its files reach, the types of the libraries among
it: lessons that each put a folder on the path with the module names every lesson has cost one such reading each. A place
may also answer what the rule leaves open: a name that two places hold, or a module that has nothing of what the file takes.
No path says what the rule says then, and the file is read without the places: what it calls by a name it takes from there
is known, though not what that gives.
**Where.** `python/imports.rs`, the rule, with what the code adds in `Folders::put`; `python/paths.rs`, the folder a
line writes (`Eval::folders`); `pytypes/beside.rs`, the search paths ty reads with (`TyDb::read_beside`, `TyDb::put`);
`typescript/compiled.rs`, the aliases of a configuration. Held in `engine/tests/beside.rs`.

### Uses
**What.** A relation between the pieces of the program's own code: `a` uses `b` where the code of `a` names `b`.
**In Atlas.** What the code calls, builds, extends and requests, the types it takes, gives and holds, and what it reads by
its name; a sum written in place is its variants, so what writes it uses them (Coproducts). Each use is one element of the
relation, however often the code of `a` repeats it, so the weight of a set of uses is a count of elements, and weights add
under a quotient. Two fibers are taken before anything is counted: library code is not the program's, and test code is a way in
from outside, which counts only where the place asked about holds nothing else (`Graph::own_code`).

A name that is read is used, whatever stands around it. A constant is an arrow from the terminal object, a function without
parameters (The terminal object), so a body that reads `LIMIT` uses it exactly as one that calls `limit()` uses that. A class
or a function read as a value is such an arrow too (Currying): `except Bad`, `isinstance(x, Shape)`, `sorted(xs, key=key)`
and `Role.ADMIN`, which reads the enum, use what they name, and so does a signature that names an alias. The use is of the
piece whose body reads the name, a function, a method or a class, and of the module where its own code does, in the module
that writes the name as in any other; a decorator is read by what it stands on. What a piece calls, builds or extends, or
takes as a type, it names too, and that is the one use: to read the name is no second beside it. A name is what is meant where
it stands: one that a parameter, a local or a pattern of the body binds is not the module's, one that an import in the body
gives is what that import names, there alone, and of two the innermost says; and a label (a field, a keyword, a key) names
nothing of the module. The graph holds a constant, an alias and a member of neither as a piece: the use ends at the module
that writes it, with its name (`orders.lines.LIMIT`). A value a module keeps and its functions change is a place where data
rests, and to read it is to take from that place, and no use of the module.

An import is not a use but the trace of one, and it is asked of each name it brings. Where code of the importing module uses
what a name names, the use is an element already, and the import would count it twice; where none does, the import is the
only trace the graph holds, and it is counted. A name a module hands on is one name with the one it hands on
(`orders.price` is `orders.lines.price`, where `orders/__init__.py` imports it), so an import ends where what it names is
written, through however many modules hand it on, by its name or by a star or a glob that takes every name.

A path is followed whole, one name after the other, from the place it starts in. A place is what holds names: a module, a
folder that no file stands for, a module written in place in another (`mod imp { .. }`). The last two are no piece, and
what is written in them is kept in the module around them. At each place a name is the first of these that the rest of the
path can mean: what an import of the place gives it, a library's among them, also where a module of the place has that
name (`settings`, from `orders/settings.py`); what the place writes itself; the place below it that has the name; what a
glob brings, which in Rust the place's own names stand before. What can be meant is the language's to say. In Python and
TypeScript a module and a function are values with names of their own: what is read can be the module, and
`send.cache_clear` goes on below the function. In Rust neither is a value: a path goes on below a module or a type and
never below a function, and what is read is never a module. So there `price::CENT` is of the module and `price::price` the
function where both go by `price` (`mod price; pub use price::price;`). What the language itself has by a name comes last
(`str::to_owned` beside `mod str;`). An import that gives the place its own module by the name it has (`from . import
views`) means that module.

A name a module exports something under (`export { price as cost }`) is one it gives others, and its own code goes by what
it writes. What an import names is then one of three things: a definition with what it holds; a constant or an alias, by its
own name in the module that writes it (`orders.lines.LIMIT`); or, where the import names no more (`from shop import orders`), a
module, for what is written in it and what it hands on from below it. A place that is no piece is named by the module around
it, with its name (`use crate::prelude::*`), and that import is counted where the code takes nothing by it. The rule is about the
module that imports and what the import names, and about no block, so it is settled before any quotient is taken.

Handing on is no use either. A name a module hands on is one with the one it hands on, and an identity is one on both
sides: for who imports the name, whose use ends where it is written, and for the module that hands it on, whose import
gives the thing a second address (`orders.price` for `orders.lines.price`) and does nothing with it. So that import is
no element of the relation, and a program with such a door has the uses between its other pieces, and what each offers
and lets through, that it has without it. What the door adds is said elsewhere: the names a package exports are entries
(Interface of a block).

A module hands a name on where it gives it to others under an address of its own and its own code neither reads it nor
sets it anew. Each language has its forms, and they are one: in Python an import in a package's own module, or in any
module of a name that stands in its `__all__` or that it imports by the name it has (`from orders.lines import price as
price`); in Rust a `use` that is visible outside its module (`pub`, `pub(crate)`); in TypeScript `export .. from`, and
an imported name that is exported; and a star or a glob of any of these, for the names it brings. Where code of the
module reads the name (`TOP = LIMIT + 1`) or the module sets it anew (`VAT = round(VAT, 1)`), its import is the trace of
that use, as any import is. And an import that names a module by the address it has (`from . import views` in the
package itself, `import shop.views`) gives nothing a second address: it runs that module, and is the use it is.

A library's name is written in no piece of the program, so where a module hands one on, an import of it by that address
ends in the module that hands it on.

The relation holds the uses Atlas follows. What it does not follow (a name looked up as the program runs, a call into a part
of the program it reads apart) is no element of it. So a line says that one block uses another, and where none is drawn
Atlas follows no use between them, which is not to say that there is none.
**Where.** Which names a module's code reads, `names.rs`: one walk of the module, the same for each language, which says by a
table (`Syntax`, in the reader's own `names.rs`) how it writes a name and what binds one. `GraphBuilder::add_import` and
`add_reads`, where an import and a name that is read end, with the name of a constant or an alias (`Edge::via`), and whether
an import only hands on (`Edge::hands_on`); `GraphBuilder::follow`, the path, by what a reader says of its language's places
(`Binds`); `settle_reads`, which names are uses of their own. `Graph::uses`; the uses that
count, `Graph::counted`: `Graph::dependences` between the program's own code, which `layers` and the outline read, and
`Graph::between_modules`, which the page's module panel reads. The laws are in `engine/tests/outline.rs`, the pair is
`engine/tests/pairs/outline/kept`.

### Outline
**What.** The quotient of a relation by a partition: a block uses another where a piece of the one uses a piece of the
other, and the weight of that line is the number of uses it stands for.
**In Atlas.** An outline is the quotient of *uses* by a set of blocks. A block is a name and what it holds, given by the
ids of the hierarchy (a part, a package, a module, a module's own code, a class, a function); a piece of the code stands in the
innermost of these that a block names. The outline asks nothing about where the blocks come from: a level of the
hierarchy is one set of blocks, and a level of a grouping someone gives is another (Grouping). The blocks are the values of one map, so no
two go by one name and no piece stands in two: `web` beside `shop.web`, each by the fewest of its last names that tell
it apart. A part and a package in it may share an id, so the hierarchy's id of a part is `part:shop`, beside `shop`, the
package. Quotients compose: the outline of a coarser set of blocks is the outline of a finer one taken by the map
between the two, its lines, its names and the functions others run all images of the finer ones. A use inside one block
is no line.

The program is a tree, and an outline is of a level of it: its parts beside one another, the top level of a part, what stands in a
package, and what stands in a module, which is its classes, its functions, and what is left of it, the module's own code. Below
these is no level: a class is the arrow it carries (Currying), so its methods stand with it, as the variants of a sum do with the
sum, and what is written inside a function stands with that function. A method written in another module than its class stands in
the module that writes it, and is of that module's own code.

For the outline of a package to be the quotient of the outline inside it, the blocks inside must cover every end of
every use in the package: a use with an end in none of them would be on the line of the closed package and on no line of
the open one. So a package's own module (`core itself`) is a block beside what stands in the package where it holds
code, and also where it holds none and a use starts or ends in it: a value it writes, a value it makes of what it
imports, a module it runs, an import that names no more than the package. Such a block holds no functions, and says its
uses, its names and what the package is for. An own module that only hands names on is an identity, in which no use
starts or ends (Uses), so it is no block, and nothing is lost by opening its package. The flowchart is a quotient of the
code and not of the uses, so it draws no box for a module without code (`flow::units`).

A module opens by the same rule. Its own code (`table itself`) is a block beside its classes and functions where it holds
something: a use starts or ends in it (a constant others read, an import that is the only trace of a use), it does something as
it runs (a call at its top, a place it touches), or it writes a method of another module's class. Where it holds none of these it
is no block, and no use is lost. A module of neither classes nor functions is its own code: two names for one piece, which is one
block, the module.

A package the picture passes through is a block of no level, since what stands in it is a level itself: `shop`, where `shop.orders`
and `shop.web` are the outermost blocks. Asked for by its name it is one block, as every name is: of what stands in it. One that is all
of a part beside other parts is that part, and one that holds a single block is that block.

A quotient to one block has no lines and says nothing of the program, so a place that holds one block alone, that is no test
code, is passed through to the first place in it that holds several, and where none does to the last there is. A part that holds one
block is that block, on the way in too. So the outline of a
script that is one module is of the functions in it.

Test code is in an outline where a reader asks for it, or where what is asked for holds nothing else. An outline without it is that of the
program as if its tests were not written: a package's own module that holds the tests of its modules and no more is a block with the tests
and none without, and a module that keeps a table is one either way, also where a test is all that reads it. What is opened in a picture
brings no test code to it, so a block that holds nothing else does not open there.

Asked of a place in the program, an outline has a border. The blocks are those the place holds, and the rest of the
program is one block, so that one sees who uses the place. That block is glued together from everything around it, which
no level of the program puts in one: a path out of the place into one package outside and back from another would close a
cycle no code has. So the rest stands at the border: its lines are drawn, and it is in no layer and no cycle. It is named by
the packages in it that have a line to a block or from one, which is again a quotient of the same uses: by those packages,
with the blocks taken as one. The blocks have their names already and keep them, so each of these packages goes by the least of its name
that tells it apart from the others and from what the blocks are called.

Of more than fifteen blocks, which is no longer one look, the text keeps two numbers of each block (Interface of a block):
how often the others use it, the sum over its interface, and its openness. The second alone does not tell a block in use from
one that is not: a block of types or of constants holds no function another block runs, and may be what every block uses.
**Where.** `outline.rs`: `Outline::of` of a set of `Blocks`, which one constructor makes a map; `Pieces`, the finest cut there
is, `Pieces::by`, its quotient, and `Pieces::beside`, what names the rest; `Hierarchy`, the blocks a program has.
`atlas-code outline` and the MCP tool `outline` give it as text, as data and as a
diagram; the laws are asked of every program under the pairs in `engine/tests/outline.rs`.

### Grouping
**What.** A map from the pieces of a program to blocks, given by naming some of them. The program is a tree: a function stands
in its module, the module in its package, the package in its part. A grouping puts nodes of its own into that tree, and what it
gives is a tree again, whose levels are quotients of the same uses.
**In Atlas.** A grouping is a list of groups, each a name and what it holds: ids of the program, or a group written inside it; a group
can say too that it stands further out than what it holds (below). What a group names stands in the group, and no longer where it stood. All else stands as the code says. An outline is of a level of a tree
(Outline), so it is of a level of this one by the same rules: a line, an interface, how open a block is, its entries, what it touches,
the order, the rest of the program and the way into a block are for a group what they are for a block of the code. To move a piece
is to name it in another group. There is no second notion for it.

*Where a group stands.* In the smallest block of the code that all it holds stands in. This follows from the picture: outside an opened
block stands the picture it had closed (Refinement keeps what it does not refine), so a group of three modules of one package does not
appear outside that package of itself: that it stands there is one thing more to say, which is said of the group (Further out). A group of
pieces of two packages stands where those two stand beside one another, and each of the two is then without what the group took.

*Further out.* Someone may mean a group to stand further out than that: a new package, made of modules of one. The blocks that hold all of
a group's code stand in one another, so there is one row of places a group can have, from the smallest of these blocks out to the program,
and to say where it stands is to pick one of them. The member `outside` does: it names a block of the row, and the group stands in the
smallest one outside that, the next in the row. Named is the block it leaves, not the one it comes to stand in. Each place but the first
has a block right inside it, so all of them can be said, the program itself too, which has no name where it has several parts. And it goes
on holding while the code and the group change: a group that comes to hold something of another package stands outside that block already,
and the member adds nothing. One that names a block that is around nothing the group holds can never add anything, so it is a mistake, and
is said to be, as a name of no block is. A package the picture passes through is a block of no level (Outline), so in it and just outside
it a group is drawn alike, but for the picture of that package itself. Outside the outermost, a group stands in no part, beside the parts;
a program of one part is that part, and outside it is no place. A group written in another stands as far out as that one reaches, and in
that group itself at the last. All else follows as it did: the group stands strictly above each thing it names, and outside the block it
stands in the picture is what it was.

In another group a group stands only where it is written in it. Someone may put `measure` in one group and one of its modules in
another, to ask what follows when that module stands elsewhere than the rest. The smallest block that holds the module is `measure`,
which stands in the first group; so the second stands beside the first, and where that stands in a third, beside the third, and so
on up. A group written inside another stands in the smallest block of the code too, as far as the group around it reaches: grouping
`measure` with `record` leaves a group of two modules of `measure` where it was, inside `measure`, when it is written in the new
one. Where the group around it does not reach that block, it stands in that group itself.

*It is a tree.* From a piece the way goes up: from what a group names to the group, from a group to where it stands, and from everything
else to where the code puts it. The block all of a group stands in is, in the code's tree, strictly above each thing it names, and to
stand further out or beside another group is to stand higher still. So where the way has passed a group it goes on higher in the code than
it left it, and it ends at the program. No grouping runs in circles, whatever it names, and none has to be refused for it.

*What a group can name.* An id the outline gives: a part, a package, a package's or a module's own code, a module, a class or a function.
A piece stands in the innermost of these that a group names, as it stands in the innermost id that a block names. A function is the
smallest of them. A method stays with its class, since a class is the arrow it carries (Currying), and a variant with its sum. A constant
stays with its module. An id is of the one block it is, though the ids of others may end in it (`web.page`, a function of a package `web`,
beside the module `shop.web.page`). A name an outline prints says as much as an id: of several blocks of one name the one that stands
furthest out is meant, where there is one. How far out one stands is how many names its id has. A function stands in its module and the
module in its package, and a package's own module is the package: what that writes (`shop.Config`) is a name of the package, as its
modules are, and stands further out than what one of these writes (`shop.web.Config`).

The own code of a module, `x$`, stands in the module beside its classes and functions (Outline). So a group that names it
leaves these in the module. The own module of a package that holds others is a block of the package's level with all that is
written in it, and a group that names it takes them along.

*What is left.* A module without the functions and classes that groups took is what is left of it. It says without what, and where that
is now: in the outermost group that does not hold the module as well, which is the block that stands beside it. That is said of the
module: closed on the block, opened of the place whose inside is shown, also where the way in passed through a group that holds the
module alone. Its own code beside its functions and classes never held them, so inside the module that is without nothing. A block of
which nothing is left is no block: no function or class stands in it, its module does nothing itself, no use starts or ends in it, and it
holds no block that groups took nothing from.

*Two maps.* The place says which level is drawn, the grouping what the levels are. Neither asks for the other, so they go in either
order, and a group can be the place: opened, it shows what it holds, each as itself. A folder that is a block of the code is that
block. Any other is all that lies in it, and so is one of whose block nothing is left: the largest blocks and groups that lie wholly
inside it, and beside them what of its code stands in a group that does not.

*What is the reader's and what is the code's.* The reader gives the names and what stands together. All that follows is a function of
the code and the grouping: whoever asks, in whatever order the groups and what they hold are written, gets one outline. A name is a
name and no more: a group called as a block beside it is called changes what the two go by, and nothing that is said of either. A group is
told from a block of the code wherever it is said, by what it holds, each thing named from where the group stands (`record` and
`measure.metrics`, of a group in `hpo`). It has no purpose, since no author wrote one, and that is no gap in the code. No word of an
outline judges a grouping. Groups that use one another round are a cycle, as blocks are, and whether a division is a good one is
another question. A grouping is no part of the graph, and a finding is a function of the graph alone (`check: Graph -> [Finding]`), so
no grouping changes one. Atlas makes none, suggests none and keeps none.

A line that runs back is marked where it runs against the flow of the code. A grouping says nothing of a flow, so a line that ends
at a group is marked in no way; the use it is told by is said as of any line.

What a grouping names may be gone while the code under it changes. An id that is of no block, class or function is named beside the
outline with its group, and so is a name that several go by where none stands furthest out, and the rest is drawn. What is no map is
refused: one id in two groups, or two groups of one name. So is a name that the outline has for something else, `the rest`.

An outline is of one place, and a group may stand in another. A group that is not among the blocks is named beside them with the
block it stands in; one of test code alone, which stands outside the outline of other code, as that; and one that holds nothing, or
whose code other groups hold, as empty. So no group goes unsaid, and nobody takes a grouping for one that was not read.

*The laws.* A group for each block of a level gives that level. Groups of groups, closed, are the quotient by the outer groups,
since quotients compose. An opened group shows between its blocks the uses they have without it. Outside a block that a
group stands in nothing changes by the group, but that the block opens where it held no blocks. In a program of several parts the rest
is told by what stands in each part, so a group that stands in a part is one of the blocks the rest is named by.

And what Atlas says of a proposal holds of the code that carries it out: a program with a function grouped into another module, and
the program in which it is written there, have the same pieces and the same uses between them, so their quotients are one. That law
asks that each use stands where the code that has it stands, which it does (Uses): what a function calls and what it reads go with it.
A constant stays with the module that writes it, so a module that keeps one is a block also where groups took its functions.
**Where.** `Grouping` (`outline/grouping.rs`), as it is given; `Tree` (`outline/tree.rs`), where each block stands, the one place a
grouping changes anything; `Hierarchy::grouped`. `atlas-code outline --groups`, `groups` of the MCP tool `outline`, and `Sight::groups`, of a
view; in the page `regroup` (`viewer/plan.js`; An outline as a picture). The laws are in `engine/tests/grouping.rs`, those of the page
in `engine/tests/outlines.rs`, the pair is `engine/tests/pairs/grouping`.

### Interface of a block
**What.** The image of the lines into a block: which of its elements something outside it uses.
**In Atlas.** Each use that crosses into a block names one thing the block holds: a method, a constructor or a field its
class (Currying: a class is the arrow it carries), a function or a class itself, a constant or an alias by its own name, and
a module only where an import that names no more is all the graph has. A method written in another block
than its class (`impl Shape` in `draw`) is what that block holds of it, so it goes by itself, `Shape.draw`. The interface
of a block is the set of those names, each with how often it is used and by whom. It belongs to the block and not to a line:
two blocks that use the same name use one name of it. A block's interface is empty exactly where no line ends at it. Opened,
a block offers the rest of the program what it offers closed, each name by the one block inside that holds it.

The names stand in one order, for whoever reads them, as text or in the picture: by how often they are used; among those used
equally often, by how much a use of them says, what is called, built, extended or read first, then a type that is taken, given
or held, then what only an import names; and then by name. A link is told by the use that says most in
the same sense. Of uses that say as much it is the first, by the modules and the classes they stand in, a module's functions with
its own code, and then as the code has them: what a function is called says nothing of it, so the finer cut changes nothing the
coarser one says.

The *openness* of a block is how much of it the interface lets through: of the functions the block holds, those another
block runs, by a call or by building a class, which runs the initializer that fills in the value, the class's own or a
base's. Python's `Exercise(..)` and Rust's `Exercise::new(..)` say one thing, so each runs one function. What runs what is a
relation between a piece of the code and a function, and a quotient keeps of it the pairs whose blocks differ, as it does
of the uses. Openness counts functions and nothing else, so that both numbers count one kind of thing; a type that is only
taken or held is in the interface and opens no function. A function the world runs (a command, a route, a name a package
exports) is an entry; entries are counted apart and never added, since an entry nothing in the program calls is neither used
by another block nor unused.

A block that is one function offers itself, and of one function the others run all or nothing. Both are said by how often it is
used, so what is left to say of it is its arrow: what goes in and what comes out (Signatures say the arrow).

What a block touches of the world is what its own code does there. Where that code is handed the place (`read_shelf(path)`),
the callers that name it are the program's: a file only a test names is a place of the test, and the block touches the disk as
a whole.
**Where.** `outline.rs`: `Name`, what a use names in `Quotient::offered`, its order in `Quotient::ranked` by `says`; `Openness` over `Pieces::runs`, `Ways` for the
entries, `touches`.

### One direction
**What.** A directed graph without cycles. A preorder has a quotient that is a partial order, its strongly connected
parts the classes; it is a partial order itself exactly where every class holds one element.
**In Atlas.** The packages of a part depend on one another in one direction: no package reaches back to one that depends
on it. A block depends on another where its code uses what the other holds (Uses). The blocks are the levels of the
outline (`Hierarchy::levels`): the parts of a program, the top-level packages of a part, and the packages below one
package with that package's own module beside them where it holds code or a use starts or ends in it (Outline). To hand
a name on is no use (Uses), so a package and the module it hands on from are in no cycle by that: they are in one where
that module takes a value the package's own module writes, and that module uses it. Blocks stand in an order exactly
where there is no cycle among them, and an outline then has layers: a block stands one layer below the lowest block that
uses it, so every line runs down. The blocks of a cycle have no order among themselves; they are one element of the
quotient and stand side by side, in one layer. A cycle is named with its links, the thinnest first, since the link with
the least in it is the likeliest to run against the flow, each with one use and where it is written. `layers` and the
outline take the same quotient of the same relation, so a cycle one of them says on a level is a cycle the other says,
and a link weighs the same in both. What the page says one module uses of another are the same uses, each by its kind.
**Where.** Principle `layers`; `Quotient::cycles` (`outline.rs`), which `layers` and `Outline::of` read; `Graph::between_modules`,
which the page's module panel reads (`moduleSays` in `viewer/plan.js`).

### Layered drawing
**What.** A graph without cycles can be drawn in layers, every edge pointing one way.
**In Atlas.** A route is drawn in layers from its entry to the places it reaches. A focus is three layers: what it takes,
its functions, what it gives (One fine plan, every picture its image). Its plan has no order between its functions, so a
call between two of them puts neither before the other: it is a channel of its own, drawn as an arc beside the boxes once
they are placed, and no line of the layering; the boxes are placed by their lines to the types alone. A focus is the
detail the reader asked for, so each of its boxes stands on its own, named: siblings that draw alike are one box where a
picture has an order to keep short, never in a focus. The overview is four
layers, the same reading of sentence 2 one level up: what the packages read of the world, the packages, the types that
cross between them, what they write. A type there is one box that one package gives and another takes, so no layering
puts it after the one and before the other; the layout puts every type after every package, and the arrowhead says the
way a line runs. What a package takes of a type and what it gives of it are two lines between the same two boxes, drawn on
one path with an arrowhead at each end the data runs to; a line a package reaches through another stays a line of its own
(sentence 6). A line's width and its tooltip say how many lines it stands for, since a label would stand as a layer of
its own between two columns. The layers are where a box is looked for, not a fact of the plan: the picture is the same
plan under any placing. The columns are partitions of the layers and the only order the layout is given: a box at the
top of the overview keeps no layer constraint beside its column, so every overview the plan gives is one the layout can
lay out (`engine/tests/layout.rs`).
**Where.** `design.md` §2, the viewer's layout (elkjs); `layOut` and `COLUMNS` in `viewer/plan.js`; `besides`, `columns`
and `flipped` in `viewer/index.html`.

### An outline as a picture
**What.** Two quotients of one program by one set of blocks: of what flows, and of what is used. The blocks say where in the
program one looks, the relation what one asks of it, and neither decides the other.
**In Atlas.** The flowchart draws the first, the outline the second (Uses, Outline), so the outline is a view beside the
flowchart and not a zoom of it. Both are asked of one place, a part or a focus with what is open in it, so going from the one
to the other keeps the place and changes the question. The view says which it is by one member, `outline`; a view without it is a
flowchart. The rest is all of the program that stands in none of the blocks, so that no end of a use is lost: around a class or a function it has
what else its module holds.

*One place, two sets of blocks.* The blocks cover what the relation needs: the flowchart's the code, the outline's every end of
every use. So the own module of a package that holds no code is a block of the outline where a use ends in it (Outline), and no box
of the flowchart. Each reads the name of a package as those of its own blocks that stand in it, and the folder of the package as
its name. A place goes over by its name, which the view keeps whichever of the two is drawn. The flowchart reads the name as the
smallest set of its blocks that holds it: a package's own module without a box is the package around it, which also stands for its
blocks beside it in the focus, a class of one function is that function (Currying), and every other name is itself. The outline reads a name of no block alike: the own code
of a module (`orders$`), where nothing of it is left beside the classes and functions, is the module. The way back needs no inverse, since the name was kept: the outline
is of the same block. Going over loses the block from sight and never from the view, and the flowchart says in its title what it
draws.

*Opening.* Outside an opened block stands the picture it had closed (Refinement keeps what it does not refine). A picture has a
frame for the place and one for each opened block, around the blocks in it, and a frame draws the quotient of the uses by the blocks it
holds, an opened one counting as the one block it is. So between two blocks of a frame runs the one line their closed blocks have, with
its weight, its names, the use that says most of it and its place in a cycle, and no line crosses the border of an opened block: what
crosses it is a use of the block, and a line of the frame around it. The rest of the program is a block of the frame of the place and
of no other, the same whatever is open. A frame is so a function of the blocks it holds, and opening or closing a block leaves every
other frame its blocks, its order and its lines.

What a line stands for is the finer quotient, by the innermost blocks in the picture: those that are closed, and the rest. Quotients
compose, so the uses of the lines it stands for add up to its own. That quotient is drawn where one points: at a line, the lines it
stands for; at a block, or at the title of an opened one, those that start or end in it. A line of the finer quotient whose ends are
two blocks of one frame is a line of that frame, so it is lit where it runs and not drawn twice.

What a closed block says, its interface and how open it is, is said of it and never of its frame: a use among the blocks inside
crosses their borders and not its own, so the interfaces inside are not parts of its interface. A frame of one block is no picture of
it, so a level that is passed through in an outline is passed through in the frame, whose title names the way in.

*Order.* In each frame the order is the one among what the frame holds. The picture says of every block that it stands below all that
use it: a row of a frame is a layer of the order, and the blocks of a cycle stand side by side in one row. The blocks of one layer have
no order among them, so a layer that is wide beside the window may be folded over several rows and says the same of each of them; it is
folded where that draws the picture a quarter larger. A block no line of its frame touches is in no order: a row would say that it
stands above or below another, so it stands in a grid beside the rows or below them, as wide as draws the picture largest in the
window. Which of the two it is, and how wide, is a function of the frame and the window. Within a row a person has a map all the same:
the place of a block among its neighbours is a function of the blocks and the lines of its frame, and what is opened makes room without
passing another box. The rest is in no layer (Outline): it stands above the blocks as far as it uses them and below them as far as they
use it, one block drawn twice where it does both, as the rest of a focus is. What the picture says of the order in words is read off
the same lines: that each block uses only what stands below it, which blocks use one another, or that Atlas follows no use between
them, which is no claim that there is none.

*Beside one another.* An outline is asked of one place, or of several blocks beside one another, from any level: a package beside a
module beside a class. One place is drawn as what stands in it, in layers. Blocks beside one another are to be read together, as files
are that one opens side by side, so each is a column, closed or opened. A folder is one place, in the text, the outline and the
flowchart alike, though it has no name of its own in a view, only those of the blocks in it (a folder that is a package passed through,
`shop` where `shop.orders` and `shop.web` are the outermost blocks, has that one). So the names do not tell the two apart, and no
number of them does: what was asked is said. A view says it by one member, `beside`, which speaks of the blocks in focus, so of two at
the least. Of one reading of the code the same names with it and without it are the same quotient, with the same blocks and lines,
which only stand otherwise; and the flowchart, which has no use for it, keeps it as it keeps the names, so that the way back is to the
same picture. The blocks are a set: the order in which they were asked for is no part of the picture, and two that hold the same code
are one.

A name is one block (Outline), so a view that names so many has at most so many columns. A block set beside others is asked for by its
name, so its code is in the picture where it is test code too, and the test code of the program with it, as it is where a place holds
nothing else; without `beside` the names are a place, whose test code is left out unless the view asks for it. And the view keeps the
names: one whose code is gone, as it may be while a program is worked on, has no column until it is back.

Where one of the blocks stands in another, each piece of the code stands in the innermost that names it (Outline): it is a block of its
own, and the one around it is what it holds beside that, closed and opened, and the picture says without what. A part is no more than the
blocks it holds, so beside some of them it is the others: one block that is left is that block, and where none is left there is none. A
module's own code is told from its classes and functions inside the module alone, and is the module where it is asked for with other
blocks.

A row of columns and an opened column are the order drawn along one line. What uses stands before what it uses: at its left in the
row, above it in the column. The blocks of a cycle are one element of the order, so they stand next to one another, first the one that
uses the others most and is used by them least, so that the fewest uses run back; and of one layer the block that uses most and is
used least stands first. The columns are ordered by the lines of the frame they stand in, so an opened one keeps its place in the row.

A drawing in layers is as wide as its widest layer, and of blocks that use one another round that is all of them. A list is one card
wide for every program: so an opened column is a list, and a block opened in it is a list in the list. A line to the next block of a
list runs between the two. Every other line runs beside the cards, at the left where it runs down and at the right where it runs back
up, which only a line of a cycle does. The lines into one block end in one point and share a lane, and a lane is of that block alone
where it passes, so that two lines are told apart until they come to one block. A side of a list has then no more lanes than the list
has blocks, and its width is that of a card and of its lanes, and of nothing else. In the row the same holds a quarter turned: a line
between two neighbours runs straight from the one to the other, and every other runs above the columns in the lane of the block it
ends in.

*Weight.* The width of a line grows with the square root of its uses, on one scale for a place, set by the thickest line between
the blocks of its own frame, which stays what it is whatever is open. Weights add under the quotient, so the lines a line stands for are none of them thicker than it.

*How much.* A block says how much of it the others use (Interface of a block): of its functions so many, and a bar as full. A block
whose types or constants are used, and none of its functions, says how often instead and has no bar, since an empty bar would read
as a block nobody uses. So a bar is empty exactly where Atlas follows no use of the block. A block that is one function has no bar
either, which could only be full or empty: it says how often it is used, and its signature where other blocks name what they offer
(Interface of a block). A purpose the code does not write is said
to be missing: a gap in the code is a finding, and is drawn.

*Where the page stands.* An outline is one look, so the page shows the whole of it, as long as the names on the blocks can be read.
Where they would be smaller than 11 px it stands at that size, and the block that was opened or closed last stands whole in the
window, at its top where it is larger. This is one function of the window, the picture and that block (`standOn`), so a view that
arrives with blocks open stands as one in which they were opened. A row of columns is read from the left, and none of them was opened
last where the view arrives with them: there the page stands on the first, and the row runs on to the right. Whoever zooms or moves the picture stands where they choose, and
what is opened then stays under the pointer.

*How many.* A picture says of each block what it is for and what it offers while one oversees them, up to `GLANCE` of them. Above that
a level says the names and the order, and of a block the rest once it is pointed at. It is asked of a level and not of the
picture, so opening one block leaves what the others say as it was.

*Where a reading starts.* Whoever comes to a program or a folder asks first what its blocks are for and which uses which, so the
reading starts at the outline of the place (`Starts::at`). Two places say more than their blocks do: a folder whose scripts
run one module starts at that module's route, and a file, which is one piece of a program, at its place in the flowchart. A folder
that holds all the files of the program is the program, whatever stands in its parts. A view that is given is drawn as it is given:
an address that names a place and no view is a flowchart, as a view without the member `outline` is, so the page writes the member
into the address of every outline, and an address that names nothing is where the reading starts.

*Open.* What the outline of a comparison is, is not derived. The union of two readings holds the uses of both, and two orders in
one graph may close a cycle that neither reading has: one that turns a dependence round would be told as a program where the two
blocks use one another. So the outline is drawn of one reading, and a comparison starts at the flowchart. What is drawn is a
function of the view and of the data (`drawnAs`): of a comparison it is the flowchart of the place, also where the view asks for
the outline. The view keeps what was asked, so the outline is back when the comparison is gone, and the page says why it draws the
one for the other.

*Groups.* The page cuts its outline by the program's tree, and a grouping is nodes put into that tree (Grouping). So all that is
drawn of a block is drawn of a group by the same rules: its card, its frame, its row in the order, its column. The grouping is part of
what is looked at, as the opened blocks are, so it is a member of the view, `groups`, in the form it is given in, and an empty one is
none. A page reads a view from its address, with no engine to ask, so it has the tree too: one function for what a block stands in
(`standsAt`), which a grouping changes, and one law that holds the page's outline under a grouping to the engine's.

A group goes in a view by its id, `group:Runs`, which no code has, or by its name where no code has that for its id. So an address
the page writes is read back as the picture it was written of, whatever a group is called.

Of a group alone the picture says that it is one. Its card is in the colour of what a reader chooses, has the edges of two more cards
behind it, and says what the group holds where a block has its purpose; its frame has that colour, and the words "a group" in its title.
What is said of it in words says that it is a group where code goes by its name. A line that ends at a group has no colour of a warning
(Grouping). A block a group took something from says without what and where that is, on its card, and opened, under the title of the
picture. A group that is not in the picture is named with the block it stands in, and going there opens what stands around it, as going to
a symbol does.

The flowchart's blocks are the code's own, so it draws none of a grouping, and the view keeps it. A group in focus is a place, and
the flowchart of that place is of the code the group names, each block of it whole.

A view outlives the code it was made of. A grouping whose code is gone for a part is drawn for the rest (Grouping). One that is
refused is not drawn: the page says why, in the engine's words, and stays on the picture it has; where it has none, as when an
address is opened or the code is read anew, that is the picture of the code's own tree, and the view goes on asking.

*Choosing.* A person chooses blocks in the picture or by their names, to set them beside one another or to put them in a group. A name
stands for the block that has it, a method's for the class it is written in; one that several blocks go by stands for none, and which they
are is said. The choice is a mark on the picture, as a pin is, and no part of what the picture is a function of; what is asked for with
it, the blocks in focus beside one another or the groups, is. It keeps each block as it was chosen: a module's own code beside its classes
is that code in a group, and the module in a row of columns, where it stands beside other modules.

*Steps.* To move a piece is to name it in another group (Grouping), so whatever a person does with groups in the picture is a change of
which group names what. A step is a function of the grouping and of what is asked, and what it gives is a grouping, or why it is none. So
a gesture, the button for it and the grouping written by hand agree, since they are one function and its value. There are four: blocks go
into a group, a new one or one there is; they come out of the group that holds them, and a group out of the block it stands in too, one
place further out (Grouping), and back; a group is taken apart, which is all it holds coming out; and a group is called otherwise. What a
step names it names by its id, which is of one block, so that it says the same when the code is read again.

A block goes as it stands in the picture. What groups took from it stays where it is, and a group that stands in it goes along: a group
stands in another only where it is written in it, so it is written where the block goes. What goes into a group stands in the group
itself: two blocks of which one holds the other are two blocks of it, as they are where they stand beside one another.

Outside a block that a group stands in nothing changes by the group (Grouping). So a new group is written in the innermost group that all
its blocks stand in, and what comes out of a group stands in what holds that group: where the code has it, as far as that stands there,
and else named by it. Blocks that are put in a group which is then taken apart stand as they stood. A group of which the last block came
out is none, as a block of which nothing is left is none.

What changes nothing is no step, as far as the picture tells: a block is not put in the group that holds it. Nor is one put in a group
that stands in it, since the group, which stands around what it holds, would come to stand around the block, and the step would have moved
the group. Dropped on a block of the code, two blocks are one group with the name of the block that was there, in the group that one
stands in, since it is the other that moved. Where the block comes to stand in the one it is dropped on by being named in no group, no
group need say so, and of a group where it stands outside nothing that is in that one. The code has it there then, and no other group has
what it is written in. The ground of the picture is what its blocks stand in, so a group that is dragged there is out of the block it
stood in. Which places there are to go to is what the picture tells apart: a package it passes through is no place in it.

*In sight.* The picture shows what a step was about, in its own box or in that of what it stands in, where that box stood, or else the box it
was in (`stepBoxes`), at the size it had. That box is lit, and nothing the pointer comes to lie over until it moves: the light says what the step
made. A step does not fit the picture anew, since that would move the block from where the reader let go of it. But it leaves no
window that looks past the picture, as the fitted one does not (`standWithin`): where the picture came to be smaller or stands elsewhere
it moves by the least that fills the window with it, or that has it whole in there. A reader who asked for the whole picture has the whole
after each step too, taken, taken back or taken again, until they zoom or move it, or open or close a block (`standAfter`). Of several blocks in focus those that go
into a group are in focus by that group, and so is a group of which all went into it; any other group that is gone is in focus by what it
held, and a block of the code of which nothing is left by the groups that have what stood in it. What a step moved out of the picture is
said in words, with where it stands, and so is a group that is gone since its last block left. The words of a step, beside the pointer and
in the bar, are of what it moves and where to, and are read from the step.

*Taken back.* A step leads from one view to another. Taken back, what is different between the two is made as it was, and what was changed
in the view since is left as it is: a block opened since stays open. What a reader went to look at since stays in the picture as it does
with a step, by the same function (`following`). So a step and its undo give back the view there was, and the page stands as it stood,
fitted where it was, as long as the reader has not moved it since. The steps are kept as what each changed of the view. An agent's look
that changes the groups or has none is a step too, and so the grouping of a reader is not lost by it. The page has one address, which each
view replaces, and no entry in the history of the browser for any of them; so it has none for a step.

*Pointing.* What is pointed at, from the row of groups, by its name or by an agent, is lit where it stands. A block that stands whole in
the window leaves the picture where it is, and any other is brought in by the least move. So it is in an outline, where a reader works on
the blocks they see; in the flowchart what is pointed at comes to the middle.

**Where.** `outline/cut.rs`, `Cut`, the finest cut as the page is handed it; `outlineOf` in `viewer/plan.js`, its quotients by what
each frame holds and by what is closed; `standsFor`, the lines a line stands for, and `linesAt`, those of a block; `outlineLaid`, which lays each frame out by
itself: in rows (`frameLaid`), or blocks beside one another (`Sight::beside`, `saysBeside`) as columns (`columnsLaid`), each opened one a list (`listLaid`), in the order `inLine`
gives; `Sight::outline`; `story::Starts`; `folder.rs`, what of a program a folder holds. Held by `engine/tests/outlines.rs`: the page's answer is `Outline::of` for every program under the pairs and under
`plans`, at the program, each part, each package and each module, with the test code and without, for every set of open blocks reached by
opening one after another; a name in focus is one block, a package passed through and a
part among them; the lines of a frame are those it has with everything in it closed, and the lines a line stands for add up to
it; closing a block closes what is open in it and nothing else, in whatever order they were opened; a folder
is one place in the text, the outline and the flowchart, and the flowchart of a block is of the code in it; every end of every use
stands in one block or in the rest; the words on the order, on the bar and on the rest say what the lines and the counts say, and
the width of a line grows with its uses; and in the picture as it is laid out every line but a cycle's runs down, crosses no other
block and no title and goes no way twice, a block stands in the grid exactly where no line of its frame touches it, and opening a block
leaves every other frame its rows, their order and its lines. Of blocks beside one another: they stand so where the view says it, and
never those of a folder; the same names without it have the same blocks and lines; the columns are the same in whatever order
they are asked for, a column is as wide as a card and its lanes, the page stands on the first of them where the row is too wide to read whole, no line without a cycle runs up or to the left, and two lines share a
way only from the block they leave or to the block they end in. Of groups (`regroup`, `Sight::groups`): for groupings drawn at random
the page reads what the engine reads and refuses what it refuses, in its words, and at every place, closed and opened, its outline is
the engine's; a view and its address have the groups; a group is marked, and no line that ends at one warns; and outside a block that
a group stands in the picture is what it was, the same boxes in the same places. Of steps (`asOneGroup`, `intoGroup`, `outOfGroups`, `backIn`,
`takenApart`, `calledNow`, `droppedOn` and `droppedOutside` in `viewer/plan.js`; `followStep`, `takeTurn`): of steps drawn one after another, that a step and its
undo give back the view and what was opened since; that a piece stands in the groups the step puts it in, with those of the block it went in, and any other piece where
it stood; that a gesture and its button are one step; that the bar offers each step that can be taken and none that changes nothing, and its words and
those beside the pointer say what the step does; that the picture has what a step was about, or its words say where that is; that the box that is lit
shows it, and stands where it stood or in the place of the box it was in; that before the ways back and again, in the row of the groups (`rowOf`),
stands nothing a step can change; that what a reader looks at is never a block that is gone, whatever they went to between a step and its undo; and that every step gives a grouping the engine takes, whose outline is the page's.
