use crate::{ItemId, ItemRegistry};
use serde::{Deserialize, Serialize};

/// One stack of a registered item.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u32,
}

/// Bounded inventory with atomic insertion/removal operations.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Inventory {
    pub slots: Vec<Option<ItemStack>>,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new(24).expect("the default inventory capacity is valid")
    }
}

impl Inventory {
    pub const MAX_SLOTS: usize = 256;

    pub fn new(capacity: usize) -> Result<Self, String> {
        if capacity == 0 || capacity > Self::MAX_SLOTS {
            return Err("Inventory capacity must be between 1 and 256 slots".into());
        }
        Ok(Self { slots: vec![None; capacity] })
    }

    pub fn capacity(&self) -> usize { self.slots.len() }

    pub fn count(&self, item: ItemId) -> u64 {
        self.slots.iter().flatten()
            .filter(|stack| stack.item == item)
            .map(|stack| stack.count as u64)
            .sum()
    }

    /// Inserts the entire amount or leaves the inventory unchanged.
    pub fn insert(&mut self, item: ItemId, amount: u32, registry: &ItemRegistry) -> Result<(), String> {
        if amount == 0 { return Err("Item amount must be greater than zero".into()); }
        self.validate(registry)?;
        let definition = registry.get(item).ok_or_else(|| "Item is not registered".to_string())?;
        definition.validate()?;
        let mut next = self.slots.clone();
        let stack_limit = if definition.stackable { definition.max_stack } else { 1 };
        let mut remaining = amount;

        for slot in &mut next {
            if let Some(stack) = slot {
                if stack.item == item && stack.count < stack_limit {
                    let moved = remaining.min(stack_limit - stack.count);
                    stack.count += moved;
                    remaining -= moved;
                }
            }
        }

        for slot in &mut next {
            if remaining == 0 {
                break;
            }
            if slot.is_none() {
                let moved = remaining.min(stack_limit);
                *slot = Some(ItemStack { item, count: moved });
                remaining -= moved;
            }
        }

        if remaining == 0 {
            self.slots = next;
            Ok(())
        } else {
            Err("Not enough free inventory space".into())
        }
    }

    /// Removes the entire amount or leaves the inventory unchanged.
    pub fn remove(&mut self, item: ItemId, amount: u32, registry: &ItemRegistry) -> Result<(), String> {
        if amount == 0 { return Err("Item amount must be greater than zero".into()); }
        self.validate(registry)?;
        let definition = registry.get(item).ok_or_else(|| "Item is not registered".to_string())?;
        definition.validate()?;
        if self.count(item) < amount as u64 { return Err("Not enough items in inventory".into()); }

        let mut remaining = amount;
        for index in 0..self.slots.len() {
            if let Some(mut stack) = self.slots[index] {
                if stack.item == item {
                    let taken = remaining.min(stack.count);
                    stack.count -= taken;
                    remaining -= taken;
                    self.slots[index] = if stack.count == 0 { None } else { Some(stack) };
                    if remaining == 0 { break; }
                }
            }
        }
        Ok(())
    }

    pub fn validate(&self, registry: &ItemRegistry) -> Result<(), String> {
        if self.slots.is_empty() || self.slots.len() > Self::MAX_SLOTS {
            return Err("Inventory capacity is outside the supported range".into());
        }
        for stack in self.slots.iter().flatten() {
            let definition = registry.get(stack.item)
                .ok_or_else(|| "Inventory contains an unregistered item".to_string())?;
            definition.validate()?;
            let limit = if definition.stackable { definition.max_stack } else { 1 };
            if stack.count == 0 || stack.count > limit {
                return Err(format!(
                    "Inventory stack for item {} has count {} but its allowed limit is {} (stackable: {})",
                    stack.item.0, stack.count, limit, definition.stackable
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ItemDefinition;

    fn registry() -> ItemRegistry {
        let mut registry = ItemRegistry::new();
        let mut definition_a = ItemDefinition::new(ItemId(1), "Definition A");
        definition_a.stackable = true;
        definition_a.max_stack = 64;
        registry.register(definition_a).unwrap();
        registry.register(ItemDefinition::new(ItemId(2), "Definition B")).unwrap();
        registry
    }

    #[test]
    fn inserting_one_item_does_not_create_zero_count_stacks() {
        let registry = registry();
        let mut inventory = Inventory::default();
        inventory.insert(ItemId(1), 1, &registry).unwrap();
        assert_eq!(inventory.slots.iter().flatten().count(), 1);
        assert!(inventory.slots.iter().flatten().all(|stack| stack.count > 0));
        inventory.validate(&registry).unwrap();
    }

    #[test]
    fn insertion_merges_stacks_and_spills_into_empty_slots() {
        let registry = registry();
        let mut inventory = Inventory::new(2).unwrap();
        inventory.insert(ItemId(1), 70, &registry).unwrap();
        assert_eq!(inventory.count(ItemId(1)), 70);
        assert_eq!(inventory.slots[0].unwrap().count, 64);
        assert_eq!(inventory.slots[1].unwrap().count, 6);
        inventory.validate(&registry).unwrap();
    }

    #[test]
    fn insertion_is_atomic_when_inventory_is_full() {
        let registry = registry();
        let mut inventory = Inventory::new(1).unwrap();
        inventory.insert(ItemId(1), 60, &registry).unwrap();
        let before = inventory.clone();
        assert!(inventory.insert(ItemId(1), 10, &registry).is_err());
        assert_eq!(inventory, before);
    }

    #[test]
    fn removal_spans_stacks_and_is_atomic_when_insufficient() {
        let registry = registry();
        let mut inventory = Inventory::new(2).unwrap();
        inventory.insert(ItemId(1), 70, &registry).unwrap();
        inventory.remove(ItemId(1), 65, &registry).unwrap();
        assert_eq!(inventory.count(ItemId(1)), 5);
        let before = inventory.clone();
        assert!(inventory.remove(ItemId(1), 6, &registry).is_err());
        assert_eq!(inventory, before);
    }

    #[test]
    fn non_stackable_items_use_single_item_slots() {
        let registry = registry();
        let mut inventory = Inventory::new(2).unwrap();
        inventory.insert(ItemId(2), 2, &registry).unwrap();
        assert_eq!(inventory.slots.iter().flatten().count(), 2);
        assert!(inventory.slots.iter().flatten().all(|stack| stack.count == 1));
    }
}


#[cfg(test)]
mod audit_integrity_tests {
    use super::*;
    use crate::ItemDefinition;

    #[test]
    fn mutations_reject_previously_corrupted_inventory_without_changing_it() {
        let mut registry = ItemRegistry::new();
        let mut item = ItemDefinition::new(ItemId(9), "Valid item");
        item.stackable = true;
        item.max_stack = 10;
        registry.register(item).unwrap();
        let mut inventory = Inventory::new(2).unwrap();
        inventory.insert(ItemId(9), 2, &registry).unwrap();
        inventory.slots[0] = Some(ItemStack { item: ItemId(9), count: 0 });
        let before = inventory.clone();
        assert!(inventory.insert(ItemId(9), 1, &registry).is_err());
        assert_eq!(inventory, before);
        assert!(inventory.remove(ItemId(9), 1, &registry).is_err());
        assert_eq!(inventory, before);
    }
}
