# Reality Check: Sneakernet 2.0

**Date:** 12 Nov 2026
**Purpose:** Record why the original "Sneakernet 2.0" idea (from `kiroween_2026_resurrection_team_brief_top10.md`) had to change before we built anything.
**Outcome:** We kept sneakernet but changed what it does → see `PLAN.md` and `RESEARCH.md` (Flopdy).

---

## 1. The blocker: the original idea already exists

The original Sneakernet 2.0 concept (hub + local Wi-Fi + USB content updates) is almost exactly what two established projects already do.

| Project | What it does | Scale |
|---|---|---|
| **UNICEF Learning Passport (offline)** | Central hub device stores content + student records; hub creates local Wi-Fi; students connect by browser on phones/tablets/computers; USB/SD used to update content and sync records | 188 hubs in Zimbabwe; also Philippines, Mexico, Lebanon |
| **Kolibri** (Learning Equality) | Offline learning platform: local classroom servers, USB content distribution, peer-to-peer transfer, access from devices without internet | Reported in 220+ countries and territories |

**Conclusion:** the problem is real, but the original solution is **not differentiated** enough. That matters more than whether anyone has floppy disks. Do **not** submit the original concept as it was.

## 2. The situation on the ground

Don't imagine "one generic African village." Infrastructure differs a lot between countries, cities, districts, and communities.

### Electricity access (World Bank, 2024, national figures)

| Country | Population with electricity |
|---|---|
| Ghana | 91.9% |
| Kenya | 77.0% |
| Rwanda | 72.0% |
| Nigeria | 62.5% |
| Uganda | 55.3% |
| Tanzania | 52.4% |
| DR Congo | 22.5% |
| Malawi | 15.6% |

- These are **national** figures: not rural schools, and they measure **access**, not reliability or affordability.
- Sub-Saharan Africa **rural** electricity access: ~**35.7%** (World Bank, 2024).

### Connectivity (GSMA Intelligence, Jan 2026)

- Africa had a **64% mobile internet usage gap** in 2024: coverage exists, but people don't use it.
- A major barrier: **smartphone affordability**. Coverage ≠ people can afford data.

### Four different problems, not one

1. Electricity, but limited internet
2. Mobile coverage, but data is unaffordable
3. Smartphones exist, but are shared
4. Neither reliable electricity nor enough devices

One app can't solve all four. Pick which one you serve.

## 3. How an offline school setup really works

Based on UNICEF's Zimbabwe deployment.

### Equipment

| Item | Purpose | Must we provide it? |
|---|---|---|
| Hub computer | Stores content, serves the local website | Only if the school has no suitable device |
| Wi-Fi router | Local network (no internet) | Usually part of the hub |
| USB / SD card | Carries updates and data | Yes, but cheap and reusable |
| Teacher laptop | Manages content and classes | Use existing equipment |
| Student devices | Access lessons | Shared devices are fine |
| Battery / solar | Keeps things running during outages | Depends on local power |

### Flow

```
USB / SD card (teacher brings updated content)
        ↓
Local hub (stores content, runs local website)
        ↓  local Wi-Fi, no internet
Phones · Tablets · Computers (students open e.g. http://school.local)
```

**Limitation:** if students have no devices at all, software can't fix that. The school needs some shared computers, tablets, phones, or a classroom display.

### Electricity

- UNICEF's Zimbabwe program added **solar power** to selected schools and included **teacher training**.
- UNICEF's 2026 educator framework covers hub hardware, power sources, maintenance, device lifecycle, and solar backup.
- Recommendations:
  - Don't default to a generator.
  - Use existing electricity where available; add battery backup if unreliable.
  - Off-grid: a properly sized solar + battery system.
  - Use energy-efficient equipment; make sure local technicians can maintain it.
- **Solar is not free:** batteries degrade, panels need installing, and someone must maintain them.

## 4. Could compression be the innovation?

Partly, but compression is not the biggest problem here, and gains depend on the content type.

| Content | Compression opportunity |
|---|---|
| HTML, text, documents | Often good |
| Duplicate files/resources | Excellent (deduplication) |
| MP4 video (already compressed) | Usually limited |
| JPEG photos | Often limited |
| Audio | Can improve with the right codec |
| Software updates | Delta updates avoid resending unchanged data |

- A 2 GB video collection won't become 100 MB just by using a clever algorithm.
- Deep compression costs CPU time, battery, and decompression time.

**More useful than "extreme compression":**
1. **Deduplication:** never transfer the same file twice
2. **Delta sync:** transfer only the changed parts
3. **Resumable transfer:** continue after an interruption

**Caveat:** Kolibri already supports offline USB and peer-to-peer distribution. Find a workflow they don't solve well before calling these features innovative.

## 5. What we decided because of this

| Finding | Decision |
|---|---|
| Kolibri / Learning Passport = **one-way library** (content pushed down) | Flopdy = **two-way post office**: teachers send requests, AI answers come back |
| USB alone isn't a "dead technology" | Use the **floppy disk** + **MIT DakNet** (data carried physically) as the resurrection story |
| Compression alone isn't innovative | Use dedup + delta ("only send what's missing") + best codec per type + "send the recipe, not the media" (`RESEARCH.md` §6) |
| Infrastructure differs everywhere | Software only, no custom hardware; works on existing laptops and browsers; disk opens itself (`RESEARCH.md` §6.9) |
| English-only content limits reach | AI translation at the gateway before compression (`RESEARCH.md` §6.8) |

## Sources (as referenced in the original notes)

- UNICEF: Offline Learning and Learning Passport overview; Zimbabwe deployment report; 2026 educator framework
- Learning Equality: Kolibri
- World Bank: 2024 electricity-access indicators (national and rural)
- GSMA Intelligence: January 2026 mobile internet usage gap research
