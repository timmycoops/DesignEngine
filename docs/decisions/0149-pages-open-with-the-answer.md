# 0149 — A results page opens with its answer

Date: 2027-01-01 · Status: accepted (Tim, 2027-01-01, each page marked "Build it" on the drawings; the other pages marked the same day)

From the UI lift plan, workstream 6. Each page was drawn as it was and as proposed, and Tim marked each.

## Why

A planner opens a results page to find out what the run came to. Some pages said so first (Dumps, Hauls, Trucks, the levers). Others opened
with dates and counts in small grey words, with what the page lacked, or with a table to work it out from.

## Decision

1. **A results page opens with its answer in a sentence or two**, the figures that matter in bold. Then a few key figures, then the chart,
   then the table.
2. **What holds the plan back is in the sentence** where the run knows it: the slowest month, the limit that holds a product.
3. **What a page lacks comes after what it has.** A warning stays above the sentence, as it says whether to trust it.
4. **How a part is read goes behind a mark by its title** (the card's `tip`), not in words across its head.
5. **Each sentence is a function with hand sums for tests**, in its page's own sums file. The page works out nothing.
6. **An amount in the sentence is said short**: 11.5 MBCM, 2.21 Mt, 720 kBCM, as the report's first page says it. Tables keep every figure
   in full.

## Output

The sentence says what the run dug, when it finishes, and its slowest full month. A month is full for waste, or for coal, when that work was
going on from its first hour to its last, so a month cut short by the start or the end is never called slow. Months within 2 % of each other
have no slowest. A full month with none of it dug is said as that.

Waste by period, the Gantt and a row a period are on one page, **Summary**, in place of the Gantt and By period views. Lines and By leaf stay
on their buttons. The page scrolls with the wheel, so the Gantt zooms with Ctrl and the wheel, or its slider.

The strip ratio leaves out a process that doesn't dig, such as drilling measured in BCM, as the engine does for a case. The reports beside Play
read the same sum, so they change with it.

`--schedule` holds the sentence, and its bars to the waste dug.

## Play

The panel beside the pit opens with the period at the date: what each process does in it, by the process's own name and in its unit, then how
busy each unit is. Nothing is called waste or coal here, so a model with other processes reads as its planner named them. Over four units it
says how many are busy throughout and which is the least.

**Show** ticks the processes and reporting fields the panel says. An unticked one leaves the sentence, the rows and the charts. It's kept a
schedule on the machine, not in the project, as it changes nothing the run gives. A new figure is added on Reporting, which Show opens.

`--schedule` holds the sentence in February, and a process left out and put back.

## Blend

The sentence says what the coal makes by the answer that counts (the ideal, the plant's best, or the plan), then the limit that adds the most
if it's eased, and how many months it holds in. A plan's own limits aren't known, so the limit named is the plant's best's or the ideal's, and
it says which. A figure a product follows, then the chart. That there's no plant, or no prices, comes under the chart. The worth and the
plant's hours, where it has them, keep their own sentences after the first.

`--blend` holds the coal and the product said to the result.

## Blend's Compare and Stockpiles

Compare says how much product one scenario makes against the other, and which products rise and fall. Stockpiles says which piles overfill, the
worst first, or that they all hold. The piles' charts come before the boxes typed in. Cases draws with the same bars (`BarRows` in the kit).

## Reserves table

One sentence over the Breakdown, for the node picked in the tree: its coal, the waste over it, their strip ratio, and which of its children
holds the most coal. Coal and waste are the scheduled ones where the table has them, then ROM, then in situ. In situ waste over ROM coal gives
no ratio. The table under it is as it was: leaves across and the total on the right.

`--ready` holds the sentence to the tree's own coal, and to the strip picked.

## Ready for a schedule

The sheet says whether a schedule can map the table and how many things it needs, each with its button under it. What can be dug is any field in
t or m³ that adds up, called what the table calls it, so a model needs nothing named coal or waste. This takes the place of 0117's coal and
waste line and of `ready for coal and waste only`. The stages material goes through (`Loss`, `Summary` and the like) aren't things to dig.

## Balance

The page says whether every stage holds, and what the picked node's coal went from and to. A bar follows for each thing that moved it, then the
stages as they were.

## Tables

The list opens with how many tables are ready for a schedule, when they were last run, and whose checks fail. Each has its coal, waste and strip
ratio in the list.

## Chart and pivot

They are one page: the chart, then under a chart of bars the same numbers as a pivot, added up by the engine. What the chart is stacked by goes
down and what it goes along goes across. The sentence says where a field that adds up is most, or where a quality is highest and lowest.

## Cases

The sentence says which case comes first by the measure picked, when or by how much, and which comes last. The scenario itself is named where
no case beats it. Where the last finisher waited longer for trucks than the scenario does, the hours are said, as that's usually why. A case
out of date or that can't be run isn't ranked, and one that leaves other tasks undone is said not to be compared.

A bar a case follows, green for better and red for worse, grey where the measure is neither. Then every case as rows, then what the picked case
changes at the page's full width. How cases work is behind the mark by the page's title, in place of its card.

`--cases` holds the case named first, and the bars, to the engine's own figures.

## Scenario

The page says whether the scenario can run and what stops it. Where it can, it says how much of each first year its work takes, or how long the
work lasts its units. Then a bar a process, and the tables it has. Those it hasn't fold into one line.

## Costs

The sentence says what the run costs, a BCM of waste and a tonne of coal, then the share hauling and dumping take, then how hauling's cost a
BCM goes: from the first period to the last and when it gets there, or its dearest where that's in between. Under 2 % apart it's left out. The first part was the
small line of the "Where the money goes" card. The cards under it are as they were.

`--costs` holds the sentence to the figures worked by hand.

## Equipment and Processes

Each unit's processes and rates are set on the unit, as two machines dig the same process at different rates in different places (Tim,
2027-01-01). The Rates page is gone; Across units shows every unit's rates side by side, as it does their paths. What the processes are, and their
order on a block, stay on Processes.

On the unit's Processes tab a process has the unit's own rows, then its class's. **Set for EX1 alone** copies a class's rate to the unit. The
engine is as it was: the first row that fits a block gives its rate. So **+ Place** puts its row ahead of the one for everywhere, and a row that's
never read is said.

Each tab of a unit opens with its answer: what its path comes to against its first year, what it does and how fast, or when it's here. Processes
opens with what they take down and in what order, and says where none is marked as digging, as the dependencies then link nothing.

## Dependencies

The Table sheet says how many links the rules make between how many tasks, whether there's a loop, and which rules link nothing. The table shows
only the columns with something in them. The picked rule's card has the rest of the settings that rule reads, typed there. What a rule does is a
tip on its name. Lines and Release logic are as they were.

## Groups

The page says how each grouping splits the table, by name and size where there are three groups or fewer. The plan comes first, then the rows
that make the groups.
