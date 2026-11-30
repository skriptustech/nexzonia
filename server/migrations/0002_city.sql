-- What the player built with their stars, "x:z:id;x:z:id" (see levels/src/city.rs).
ALTER TABLE progress ADD COLUMN city TEXT NOT NULL DEFAULT '';
