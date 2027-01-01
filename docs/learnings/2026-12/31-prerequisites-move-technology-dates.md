## 2026-12-31: Prerequisites move the date of a technology, and small cost cuts don't

- **Measured (#4768), 960 paired games of six Normal AI empires:** making Combustion need Steam Power and Flight need Automobile moved Steam Power from 1895 to 1835 and Flight from 1835 to 1889. Cutting the cost of Railways, Electricity, Banking, Printing Press, Indirect Fire or Replaceable Parts by 3% to 9% moved each by 0 to 10 years.
- **Cause:** the AI ranks a technology mainly by what it gives. A technology that leads to nothing it wants is left until last at almost any price.
- **Do:** to bring a technology forward, put something the AI wants behind it, or change what the AI thinks it is worth. Read the dates from `telemetry.era_pacing.tech_turns` in the benchmark's JSON.
- **Measured again on 2027-01-01** with trade roads that make a technology 20% cheaper (#5021): Steam Power 1889 to 1820, Flight 1816 to 1882. Most later technologies came 5 to 20 years sooner than in the first run, before and after the change. The cheaper roads are the likely cause. No run tested them alone.
