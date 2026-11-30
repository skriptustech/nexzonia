-- What the player built with their stars, "x:z:id;x:z:id" (see game/buildings.js).
ALTER TABLE progress ADD COLUMN city TEXT NOT NULL DEFAULT '';
