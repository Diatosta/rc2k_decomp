//! The lists of named presets the stage editor keeps (the wall presets and the road presets): the
//! rules for adding one, renaming it and taking it away are the same for both.

use super::EditError;
use super::wall_preset::check_name;

/// A preset that goes by a name.
pub trait Named {
    fn name(&self) -> &str;
    fn set_name(&mut self, name: &str);
}

/// `item` kept at the end of `list`: refused when its name is taken or the list holds `most`.
pub fn add<T: Named>(list: &mut Vec<T>, item: T, most: usize) -> Result<(), EditError> {
    check_name(item.name())?;
    if list.iter().any(|p| p.name() == item.name()) {
        return Err(EditError::new(format!(
            "there is a preset \"{}\" already",
            item.name()
        )));
    }
    if list.len() >= most {
        return Err(EditError::new(format!("there is room for {most} presets")));
    }
    list.push(item);
    Ok(())
}

/// Preset `at` called `name`.
pub fn rename<T: Named>(list: &mut [T], at: usize, name: &str) -> Result<(), EditError> {
    check_name(name)?;
    if list
        .iter()
        .enumerate()
        .any(|(n, p)| n != at && p.name() == name)
    {
        return Err(EditError::new(format!(
            "there is a preset \"{name}\" already"
        )));
    }
    list.get_mut(at)
        .ok_or_else(|| EditError::new("that preset is not there"))?
        .set_name(name);
    Ok(())
}

/// Preset `at` taken away.
pub fn delete<T: Named>(list: &mut Vec<T>, at: usize) -> Result<T, EditError> {
    if at >= list.len() {
        return Err(EditError::new("that preset is not there"));
    }
    Ok(list.remove(at))
}
